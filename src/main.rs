use anyhow::{Context, Result};
use memmap2::Mmap;
use memchr::memchr;
use rayon::prelude::*;
use std::fs::File;
use std::io::{self, Write};
use indicatif::ParallelProgressIterator;

/// Statistics for a weather station's temperature measurements.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Stats {
    /// Minimum temperature recorded (in tenths of degrees).
    min: i16,
    /// Maximum temperature recorded (in tenths of degrees).
    max: i16,
    /// Sum of all temperatures recorded (in tenths of degrees).
    sum: i64,
    /// Total number of measurements.
    count: u64,
}

impl Stats {
    /// Creates a new `Stats` instance from a single temperature measurement.
    #[inline]
    fn new(temp: i16) -> Self {
        Self {
            min: temp,
            max: temp,
            sum: temp as i64,
            count: 1,
        }
    }

    /// Updates the statistics with a new temperature measurement.
    #[inline]
    fn update(&mut self, temp: i16) {
        if temp < self.min {
            self.min = temp;
        }
        if temp > self.max {
            self.max = temp;
        }
        self.sum += temp as i64;
        self.count += 1;
    }

    /// Merges another `Stats` into this one.
    #[inline]
    fn merge(&mut self, other: &Self) {
        if other.min < self.min {
            self.min = other.min;
        }
        if other.max > self.max {
            self.max = other.max;
        }
        self.sum += other.sum;
        self.count += other.count;
    }
}

/// Size of the hash table. Must be a power of two.
const TABLE_SIZE: usize = 32768;

/// An entry in the `FastMap`.
#[derive(Clone, Copy)]
struct Entry {
    /// Hash of the station name.
    hash: u64,
    /// Start position of the station name in the memory-mapped file.
    start: usize,
    /// Length of the station name.
    len: usize,
    /// Statistics for the station.
    stats: Stats,
    /// Whether this entry is occupied.
    is_set: bool,
}

/// A simple, fixed-size hash map for fast station lookups.
struct FastMap {
    /// The underlying hash table.
    table: Vec<Entry>,
}

impl FastMap {
    /// Creates a new `FastMap` with initialized entries.
    fn new() -> Self {
        let table = vec![
            Entry {
                hash: 0,
                start: 0,
                len: 0,
                stats: Stats {
                    min: 1000,
                    max: -1000,
                    sum: 0,
                    count: 0,
                },
                is_set: false,
            };
            TABLE_SIZE
        ];
        Self { table }
    }

    /// Computes a hash for the given byte slice.
    #[inline]
    fn hash(s: &[u8]) -> u64 {
        let len = s.len();
        let mut h = len as u64;
        if len >= 8 {
            h = h.wrapping_add(u64::from_le_bytes(s[0..8].try_into().expect("slice length is at least 8")));
        } else if len >= 4 {
            h = h.wrapping_add(u32::from_le_bytes(s[0..4].try_into().expect("slice length is at least 4")) as u64);
        } else if len > 0 {
            h = h.wrapping_add(s[0] as u64);
        }
        h.wrapping_mul(0x517cc1b727220a95)
    }

    /// Finds the index for a station name in the hash table.
    ///
    /// Returns `Ok(index)` if found, or `Err(index)` if not found (pointing to the insertion spot).
    #[inline]
    fn find_index(&self, name: &[u8], h: u64, mmap: &Mmap) -> Result<usize, usize> {
        let mut idx = (h as usize) & (TABLE_SIZE - 1);
        loop {
            let entry = unsafe { self.table.get_unchecked(idx) };
            if !entry.is_set {
                return Err(idx);
            }
            if entry.hash == h
                && entry.len == name.len()
                && unsafe { mmap.get_unchecked(entry.start..entry.start + entry.len) } == name
            {
                return Ok(idx);
            }
            idx = (idx + 1) & (TABLE_SIZE - 1);
        }
    }

    /// Gets a mutable reference to the `Stats` for a station name.
    ///
    /// If the station is not in the map, it is inserted.
    #[inline]
    fn get_mut(&mut self, name: &[u8], h: u64, mmap: &Mmap, current_pos: usize) -> &mut Stats {
        match self.find_index(name, h, mmap) {
            Ok(idx) => unsafe { &mut self.table.get_unchecked_mut(idx).stats },
            Err(idx) => {
                let entry = unsafe { self.table.get_unchecked_mut(idx) };
                entry.is_set = true;
                entry.hash = h;
                entry.start = current_pos;
                entry.len = name.len();
                &mut entry.stats
            }
        }
    }
}

/// Parses a temperature string like "12.3" or "-45.6" into an `i16` representing tenths of degrees.
#[inline]
fn parse_temp(s: &[u8]) -> i16 {
    let mut i = 0;
    let neg = if s[0] == b'-' {
        i = 1;
        true
    } else {
        false
    };

    let mut res = (s[i] - b'0') as i16;
    i += 1;
    if i < s.len() && s[i] != b'.' {
        res = res * 10 + (s[i] - b'0') as i16;
        i += 1;
    }
    i += 1; // Skip '.'
    if i < s.len() {
        res = res * 10 + (s[i] - b'0') as i16;
    }

    if neg {
        -res
    } else {
        res
    }
}

/// Reads "measurements.txt", processes it in parallel, and prints statistics for each station.
///
/// # Errors
///
/// Returns an error if the file cannot be opened, memory-mapped, or if parsing fails.
fn main() -> Result<()> {
    let file = File::open("measurements.txt").context("failed to open measurements.txt")?;
    // SAFETY: Memory mapping is used for high-performance reading. The file is assumed
    // to be stable during the execution of this program.
    let mmap = unsafe { Mmap::map(&file).context("failed to memory-map measurements.txt")? };

    let num_cpus = rayon::current_num_threads();
    let chunk_size = mmap.len() / num_cpus;

    let mut chunk_starts = Vec::with_capacity(num_cpus + 1);
    chunk_starts.push(0);
    for i in 1..num_cpus {
        let mut pos = i * chunk_size;
        while pos < mmap.len() && mmap[pos] != b'\n' {
            pos += 1;
        }
        if pos < mmap.len() {
            pos += 1;
        }
        chunk_starts.push(pos);
    }
    chunk_starts.push(mmap.len());

    let results: Vec<FastMap> = (0..num_cpus)
        .into_par_iter()
        .progress_count(num_cpus as u64)
        .map(|idx| {
            let start = chunk_starts[idx];
            let end = chunk_starts[idx+1];
            let chunk = &mmap[start..end];
            let mut map = FastMap::new();
            
            let mut i = 0;
            while i < chunk.len() {
                if let Some(j) = memchr(b';', &chunk[i..]) {
                    let semicolon_pos = i + j;
                    let station = &chunk[i..semicolon_pos];
                    let current_pos = start + i;
                    let h = FastMap::hash(station);
                    
                    i = semicolon_pos + 1;
                    
                    let mut nl = 0;
                    while i + nl < chunk.len() && unsafe { *chunk.get_unchecked(i + nl) } != b'\n' {
                        nl += 1;
                    }
                    
                    let temp_bytes = &chunk[i..i+nl];
                    let temp_bytes = if !temp_bytes.is_empty() && temp_bytes[temp_bytes.len()-1] == b'\r' {
                        &temp_bytes[..temp_bytes.len()-1]
                    } else {
                        temp_bytes
                    };
                    let temp = parse_temp(temp_bytes);
                    
                    let stats = map.get_mut(station, h, &mmap, current_pos);
                    if stats.count == 0 {
                        *stats = Stats::new(temp);
                    } else {
                        stats.update(temp);
                    }
                    
                    i += nl + 1;
                } else {
                    break;
                }
            }
            map
        })
        .collect();

    let mut final_map: std::collections::BTreeMap<Vec<u8>, Stats> = std::collections::BTreeMap::new();
    for map in results {
        for entry in map.table {
            if entry.is_set {
                let name = mmap[entry.start..entry.start + entry.len].to_vec();
                final_map.entry(name)
                    .and_modify(|s| s.merge(&entry.stats))
                    .or_insert(entry.stats);
            }
        }
    }

    let mut stdout = io::BufWriter::new(io::stdout());
    write!(stdout, "{{")?;
    for (i, (name, stats)) in final_map.into_iter().enumerate() {
        if i > 0 {
            write!(stdout, ", ")?;
        }
        let min = stats.min as f64 / 10.0;
        let max = stats.max as f64 / 10.0;
        let mean = (stats.sum as f64 / stats.count as f64) / 10.0;
        write!(
            stdout,
            "{}={:.1}/{:.1}/{:.1}",
            String::from_utf8_lossy(&name),
            min,
            mean,
            max
        )?;
    }
    writeln!(stdout, "}}")?;
    stdout.flush()?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_temp() {
        assert_eq!(parse_temp(b"12.3"), 123);
        assert_eq!(parse_temp(b"-12.3"), -123);
        assert_eq!(parse_temp(b"1.2"), 12);
        assert_eq!(parse_temp(b"-1.2"), -12);
        assert_eq!(parse_temp(b"0.0"), 0);
        assert_eq!(parse_temp(b"99.9"), 999);
        assert_eq!(parse_temp(b"-99.9"), -999);
    }

    #[test]
    fn test_stats_update() {
        let mut stats = Stats::new(100);
        stats.update(200);
        stats.update(50);
        assert_eq!(stats.min, 50);
        assert_eq!(stats.max, 200);
        assert_eq!(stats.sum, 350);
        assert_eq!(stats.count, 3);
    }

    #[test]
    fn test_stats_merge() {
        let mut s1 = Stats::new(100);
        s1.update(200);
        let mut s2 = Stats::new(50);
        s2.update(150);
        s1.merge(&s2);
        assert_eq!(s1.min, 50);
        assert_eq!(s1.max, 200);
        assert_eq!(s1.sum, 500);
        assert_eq!(s1.count, 4);
    }

    #[test]
    fn test_fast_map_hash() {
        let h1 = FastMap::hash(b"station1");
        let h2 = FastMap::hash(b"station1");
        let h3 = FastMap::hash(b"station2");
        assert_eq!(h1, h2);
        assert_ne!(h1, h3);
    }
}

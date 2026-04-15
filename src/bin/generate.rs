use anyhow::{Context, Result};
use std::fs::File;
use std::io::{BufWriter, Write};
use rand::prelude::*;
use indicatif::ProgressBar;

/// Generates a "measurements.txt" file with 10 million random temperature measurements.
///
/// # Errors
///
/// Returns an error if the file cannot be created or written to.
fn main() -> Result<()> {
    let stations = [
        "Abidjan", "Adelaide", "Algiers", "Amsterdam", "Anadyr", "Ankara", "Antananarivo", "Asuncion", "Athens", "Atiu",
        "Auckland", "Austin", "Baghdad", "Baku", "Bamako", "Bangkok", "Bangui", "Banjul", "Barcelona", "Basra", "Bata",
        "Batumi", "Beijing", "Beirut", "Belgrade", "Belmopan", "Bengaluru", "Bergen", "Berlin", "Bermuda", "Bern",
        "Bishkek", "Bissau", "Blantyre", "Bloemfontein", "Bogota", "Boise", "Bordeaux", "Bosaso", "Braco", "Brasilia",
        "Bratislava", "Brazzaville", "Bridgetown", "Brisbane", "Brussels", "Bucharest", "Budapest", "Buenos Aires",
        "Bujumbura", "Bulawayo", "Burnie", "Busan", "Cabo San Lucas", "Cairns", "Cairo", "Calgary", "Canberra", "Cape Town",
        "Caracas", "Casablanca", "Castries", "Cebu", "Charlotte", "Chiang Mai", "Chisinau", "Chittagong", "Chongqing",
        "Christchurch", "City of San Marino", "Colombo", "Columbus", "Conakry", "Copenhagen", "Cotonou", "Cracow", "Da Nang",
        "Dar es Salaam", "Darwin", "David", "Debrecen", "Denver", "Detroit", "Dhaka", "Dikson", "Dili", "Djibouti", "Dodoma",
        "Doha", "Donegal", "Douala", "Dubai", "Dublin", "Dunedin", "Durban", "Dushanbe", "Edinburgh", "Edmonton", "El Paso",
        "Entebbe", "Erbil", "Erzurum", "Fairbanks", "Fianarantsoa", "Flores,  Petén", "Frankfurt", "Freeport", "Freetown",
        "Fukuoka", "Gaberonne", "Gabo Island", "Gaalkacyo", "Gafsa", "Galle", "Gander", "Ganzhou", "Gasteiz", "George Town",
        "Georgetown", "Gibraltar", "Gitega", "Giza", "Gladstone", "Glasgow", "Gonggar", "Guadalajara", "Guangzhou",
        "Guatemala City", "Guayaquil", "Gujranwala", "Hachiōji", "Hakodate", "Halifax", "Hamburg", "Hamilton", "Hanoi",
        "Harare", "Harbin", "Hargeisa", "Hat Yai", "Havana", "Helsinki", "Heraklion", "Hiroshima", "Ho Chi Minh City",
        "Hobart", "Honiara", "Honolulu", "Houston", "Huambo", "Hubli", "Hyderabad", "Ibadan", "Iqaluit", "Irkutsk",
        "Istanbul", "İzmir", "Jacksonville", "Jakarta", "Jayapura", "Jerusalem", "Johannesburg", "Jos", "Juba", "Kabul",
        "Kampala", "Kandi", "Kano", "Kansas City", "Karachi", "Karaj", "Kashgar", "Kathmandu", "Khartoum", "Kingston",
        "Kinshasa", "Kiritimati", "Kolkata", "Kuala Lumpur", "Kumasi", "Kunming", "Kuopio", "Kuwait City", "Kyiv", "Kyoto",
        "La Ceiba", "La Paz", "Lagos", "Lahore", "Libreville", "Lilongwe", "Lima", "Lisbon", "Livingstone", "Ljubljana",
        "Lodwar", "Lome", "London", "Los Angeles", "Louisville", "Luanda", "Lubumbashi", "Lusaka", "Luxembourg City",
        "Lviv", "Lyon", "Ma'an", "Madang", "Madrid", "Mahajanga", "Makassar", "Malabo", "Malé", "Managua", "Manaus",
        "Manila", "Maputo", "Marrakesh", "Marseille", "Maun", "Medan", "Medellin", "Medina", "Melbourne", "Memphis",
        "Mexicali", "Mexico City", "Miami", "Milan", "Milwaukee", "Minneapolis", "Minsk", "Mogadishu", "Mombasa", "Monaco",
        "Moncton", "Monterrey", "Montreal", "Moscow", "Mumbai", "Muscat", "Mzuzu", "N'Djamena", "Naha", "Nairobi",
        "Nakhon Ratchasima", "Napier", "Naples", "Nashville", "Nassau", "Ndola", "New Delhi", "New Orleans", "New York City",
        "Ngaoundéré", "Niamey", "Nicosia", "Niigata", "Nouadhibou", "Nouméa", "Novosibirsk", "Nuuk", "Odesa", "Odienné",
        "Oklahoma City", "Omaha", "Oranjestad", "Oslo", "Ottawa", "Ouagadougou", "Ouargla", "Palermo", "Palm Springs",
        "Palmerston North", "Panama City", "Papeete", "Paramaribo", "Paris", "Perth", "Petropavlovsk-Kamchatskiy",
        "Philadelphia", "Phnom Penh", "Phoenix", "Pittsburgh", "Pointe-Noire", "Pontianak", "Port Moresby", "Port of Spain",
        "Port Vila", "Port-au-Prince", "Portland (OR)", "Porto", "Prague", "Praia", "Pretoria", "Pyongyang", "Quebec City",
        "Quito", "Rabat", "Rangoon", "Recife", "Reykjavík", "Riyadh", "Rome", "Roseau", "Rostov-on-Don", "Sacramento",
        "Saint-Pierre", "Salt Lake City", "San Antonio", "San Diego", "San Francisco", "San Jose", "San José", "San Juan",
        "San Salvador", "Sana'a", "Santa Cruz de Tenerife", "Santa Maria", "Santiago", "Santo Domingo", "São Paulo",
        "Sapporo", "Sarajevo", "Saskatoon", "Seattle", "Seoul", "Seville", "Shanghai", "Sharjah", "Singapore", "Skopje",
        "Sochi", "Sofia", "Sogndal", "Sousse", "Split", "St. John's", "St. Petersburg", "St. Thomas", "Stockholm", "Surabaya",
        "Suva", "Suwon", "Sydney", "Tabora", "Tabriz", "Taipei", "Tallinn", "Tamale", "Tamanrasset", "Tampa", "Tashkent",
        "Tauranga", "Tbilisi", "Tegucigalpa", "Tehran", "Tel Aviv", "Thessaloniki", "Thiruvananthapuram", "Tijuana", "Timbuktu",
        "Tirana", "Tokyo", "Tomsk", "Toronto", "Tromsø", "Trondheim", "Tshane", "Tucson", "Tunis", "Ulaanbaatar", "Upington",
        "Ürümqi", "Vaduz", "Valencia", "Valletta", "Vancouver", "Veraval", "Verkhoyansk", "Victoria", "Vienna", "Vientiane",
        "Villahermosa", "Vilnius", "Virginia Beach", "Vladivostok", "Warsaw", "Washington, D.C.", "Wau", "Wellington",
        "Whitehorse", "Wichita", "Willemstad", "Winnipeg", "Wrocław", "Xi'an", "Yakutsk", "Yangon", "Yaoundé", "Yerevan",
        "Yokohama", "Zambia", "Zürich"
    ];

    let file = File::create("measurements.txt").context("failed to create measurements.txt")?;
    let mut writer = BufWriter::new(file);

    let mut rng = rand::rng();

    let pb = ProgressBar::new(10_000_000);
    pb.set_message("Generating measurements");

    for _ in 0..10_000_000 {
        let station = stations.choose(&mut rng).expect("stations list is not empty");
        let temp = rng.random_range(-999..1000) as f32 / 10.0;
        writeln!(writer, "{};{:.1}", station, temp).context("failed to write measurement")?;
        pb.inc(1);
    }
    pb.finish_with_message("Generation complete");

    Ok(())
}

use std::fs::File;
use rodio::{Decoder, Source};

#[test]
fn test_flac_with_raw_file() {
    // Test with a FLAC file using raw File
    let test_file = "/home/madara/Music/Song/2007 - Graduation/The Glory - Kanye West.flac";
    
    if std::path::Path::new(test_file).exists() {
        match File::open(test_file) {
            Ok(file) => {
                match Decoder::new(file) {
                    Ok(decoder) => {
                        println!("FLAC Decoder created successfully with raw File!");
                        println!("Total duration: {:?}", decoder.total_duration());
                        println!("Channels: {}", decoder.channels());
                        println!("Sample rate: {}", decoder.sample_rate());
                    }
                    Err(e) => {
                        println!("FLAC Decoder error with raw File: {:?}", e);
                    }
                }
            }
            Err(e) => {
                println!("File open error: {:?}", e);
            }
        }
    } else {
        println!("Test file not found, skipping FLAC test");
    }
}
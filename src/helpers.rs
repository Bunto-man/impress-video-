use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::Command;

/// Helper function to securely read a number from the terminal
/// - Prompt is the number entered by the user thru keyboard
/// - Default number for videos is set to half of the size of the selected video
/// - Default for the choice of processor is set to the CPU fallback option
pub fn prompt_for_number(prompt: &str, default: f64) -> f64 {
    loop {
        let mut input = String::new();
        print!("{} [default {}]: ", prompt, default);
        io::stdout().flush().unwrap();

        io::stdin().read_line(&mut input).unwrap();
        let trimmed = input.trim();

        // If the user just presses Enter, accept the default
        if trimmed.is_empty() {
            return default;
        }

        // Attempt to parse the string into an f64 (decimal number)
        match trimmed.parse::<f64>() {
            Ok(valid_number) => {
                // If it is a valid number, break the loop and return it
                return valid_number;
            }
            Err(_) => {
                // If they typed text or symbols, print an error and restart the loop
                println!("ERROR: Invalid input. Please type a valid number.");
                continue;
            }
        }
    }
}

/// Uses ffprobe to extract the exact length of the video in seconds
pub fn get_video_duration(file_path: &str) -> Result<f64, String> {
    let output = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
            file_path,
        ])
        .output()
        .map_err(|e| format!("Failed to execute ffprobe: {}", e))?;

    let duration_str = String::from_utf8_lossy(&output.stdout);
    duration_str
        .trim()
        .parse::<f64>()
        .map_err(|_| "Could not parse video duration.".to_string())
}
///cuts the name out of the file, ready for pasting.
pub fn get_file_name(file_path: &str) -> String {
    Path::new(file_path)
        .file_stem() // Extracts the name without the extension
        .and_then(|name| name.to_str())
        .unwrap_or("")
        .to_string() // Converts the slice into an owned String
}
//make a new function to get the current size of the video...
pub fn get_file_size(file_path: &str) -> Result<f64, String> {
    let metadata =
        fs::metadata(file_path).map_err(|e| format!("Failed to read file metadata: {}", e))?;

    let size_in_bytes = metadata.len();
    let size_in_mb = size_in_bytes as f64 / 1_048_576.0;

    Ok(size_in_mb)
}
///This is a simple function to stop all the clutter.
/// Char -> The char is either a real character, or the program returns an 'n'
/// For reference, any character other than Y and y are program ending.
pub fn ending() -> char {
    println!("type Y to continue");
    let mut choice = String::new();
    io::stdin()
        .read_line(&mut choice)
        .expect("Failed to read...");
    let choice: char = match choice.trim().parse() {
        Ok(char) => char,
        Err(_) => 'n',
    };
    choice
}

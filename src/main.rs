mod helpers;
use crate::helpers::ending;
use crate::helpers::{get_file_name, get_file_size, get_video_duration, prompt_for_number};
use rfd::FileDialog;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

fn main() {
    let mut loops: u16 = 0;
    //first, select a GPU choice for the rest of the program.
    println!("This program will take any video you choose to compress.");
    let mut total_compressed: f64 = 0.0;
    let gpu_choice = prompt_for_number(
        "Select your GPU Architecture: \n[1] CPU (Universal) \n[2] NVIDIA \n[3] AMD \n[4] Intel \n[5] Apple Mac\nOR Press ENTER to use CPU",
        1.0,
    ) as u32;
    //let mut loops = 0;
    //--------------------------------------------------------------------------------------
    loop {
        println!("\nSelect a video to compress...");

        //Pick the input video
        let input_path = match FileDialog::new()
            .add_filter("Videos", &["mp4", "avi", "mov", "webm", "mkv", "wmv"])
            .pick_file()
        {
            Some(path) => path,
            None => {
                println!("ERROR : No file selected.\nTry again.");
                continue;
            }
        };
        //the path to the video
        let input_str = input_path.to_string_lossy().to_string();
        println!("Selected: {}", input_str);

        // Get the duration of the video
        let duration = match get_video_duration(&input_str) {
            Ok(d) => d,
            Err(e) => {
                eprintln!(
                    "ERROR: Error reading video metadata: {}. Is FFmpeg installed?",
                    e
                );
                return;
            }
        };
        //make it pretty.
        println!(
            "------------------------------------------------
        VIDEO DETAILS: "
        );
        println!("Video Duration Detected: {:.2} seconds", duration);

        let file_size_mb = match get_file_size(&input_str) {
            Ok(size) => size,
            Err(e) => {
                eprintln!("Error: {}", e);
                return;
            }
        };
        println!("Original Video Size: {:.2} MB", file_size_mb);

        let mut filename = String::from(get_file_name(&input_str));
        println!("Original Video Name: {filename}");
        //dec 9th new mode:
        let mode = prompt_for_number(
            "Select Compression Mode:\n[1] Visually Lossless / Quality Mode (H.265 CRF - Recommended)\n[2] Exact Target File Size Mode (MB)\n",
            1.0,
        ) as u32;
        match mode {
            //super important for V2 Onwards.
            1 => {
                let quality_level = prompt_for_number(
                    "Select Quality:\n[1] Visually Lossless (Larger, ~CRF 20)\n[2] High Quality / Balanced (~CRF 24)\n[3] Max Compression (~CRF 28)\n",
                    2.0,
                ) as u32;

                // Lower CRF = higher quality (for CPU/NVIDIA/AMD/Intel)
                // Apple VideoToolbox uses 1-100 where HIGHER = higher quality
                let (crf, mac_q) = match quality_level {
                    1 => ("20", "75"),
                    3 => ("28", "50"),
                    _ => ("24", "65"),
                };

                // Calculate the original video's average bitrate (bits per second) IMPORTANT TO MODE 1.
                let original_total_bitrate = (file_size_mb * 8_388_608.0) / duration;
                let audio_bps = 128_000.0;
                // Cap video at 85% of the original file's budget so Quality Mode cannot inflate it
                let max_video_bps = ((original_total_bitrate * 0.85) - audio_bps).max(100_000.0);
                let maxrate_str = format!("{:.0}", max_video_bps);
                let bufsize_str = format!("{:.0}", max_video_bps * 2.0);
                // Target average for AMD vbr_peak (70% of original)
                let amd_target_str = format!(
                    "{:.0}",
                    (original_total_bitrate * 0.70 - audio_bps).max(80_000.0)
                );

                let mut ffmpeg_args = vec!["-y", "-i", &input_str];

                match gpu_choice {
                    2 => {
                        // NVIDIA HEVC: Capped VBR quality mode
                        ffmpeg_args.extend_from_slice(&[
                            "-c:v",
                            "hevc_nvenc",
                            "-preset",
                            "p7",
                            "-tune",
                            "hq",
                            "-rc",
                            "vbr",
                            "-cq",
                            crf,
                            "-b:v",
                            "0",
                            "-maxrate",
                            &maxrate_str,
                            "-bufsize",
                            &bufsize_str,
                        ]);
                    }
                    3 => {
                        // AMD HEVC: vbr_peak obeys -maxrate (unlike cqp, which ignores caps)
                        ffmpeg_args.extend_from_slice(&[
                            "-c:v",
                            "hevc_amf",
                            "-quality",
                            "quality",
                            "-rc",
                            "vbr_peak",
                            "-b:v",
                            &amd_target_str,
                            "-maxrate",
                            &maxrate_str,
                            "-bufsize",
                            &bufsize_str,
                        ]);
                    }
                    4 => {
                        // Intel QuickSync HEVC: Capped ICQ
                        ffmpeg_args.extend_from_slice(&[
                            "-c:v",
                            "hevc_qsv",
                            "-preset",
                            "slower",
                            "-global_quality",
                            crf,
                            "-maxrate",
                            &maxrate_str,
                            "-bufsize",
                            &bufsize_str,
                        ]);
                    }
                    5 => {
                        // Apple Mac HEVC
                        ffmpeg_args.extend_from_slice(&[
                            "-c:v",
                            "hevc_videotoolbox",
                            "-q:v",
                            mac_q,
                            "-maxrate",
                            &maxrate_str,
                        ]);
                    }
                    _ => {
                        // CPU H.265: Capped CRF (VBV-constrained)
                        ffmpeg_args.extend_from_slice(&[
                            "-c:v",
                            "libx265",
                            "-preset",
                            "slow",
                            "-crf",
                            crf,
                            "-maxrate",
                            &maxrate_str,
                            "-bufsize",
                            &bufsize_str,
                        ]);
                    }
                }
                filename.push_str("_autocompressed");
                if loops > 0 {
                    let numloop = stringify!(loops);
                    filename.push_str(numloop);
                }
                //add the output:
                let output_path = match FileDialog::new()
                    .set_file_name(&filename)
                    .add_filter("MP4 Video", &["mp4"])
                    .save_file()
                {
                    Some(path) => path,
                    None => {
                        println!("No save location selected. Cancelled.");
                        return;
                    }
                };

                let mut output_str = output_path.to_string_lossy().to_string();

                if !output_str.to_lowercase().ends_with(".mp4") {
                    output_str.push_str(".mp4");
                }
                // -tag:v hvc1 guarantees MP4 playback compatibility across Windows, Mac, and phones
                // -c:a copy keeps the original audio untouched (swap to "-c:a", "aac", "-b:a", "128k" to shrink audio too)
                ffmpeg_args.extend_from_slice(&["-tag:v", "hvc1", "-movflags", "+faststart"]);

                // 2. Put the input_ext check HERE (replaces hardcoded -c:a aac -b:a 128k)
                let input_ext = Path::new(&input_str)
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_lowercase();

                if input_ext == "mp4" || input_ext == "mov" {
                    ffmpeg_args.extend_from_slice(&["-c:a", "copy"]);
                } else {
                    ffmpeg_args.extend_from_slice(&["-c:a", "aac", "-b:a", "128k"]);
                }

                // 3. Push the output file path LAST
                ffmpeg_args.push(&output_str);

                let status = Command::new("ffmpeg")
                    .args(&ffmpeg_args)
                    .stdin(Stdio::null())
                    .status()
                    .expect("Failed to start FFmpeg");

                if status.success() {
                    let actual_mb = get_file_size(&output_str).unwrap_or(f64::MAX);
                    //check that the file isn't actually bigger.
                    if actual_mb >= file_size_mb {
                        // Delete the bloated output immediately
                        let _ = fs::remove_file(&output_str);
                        eprintln!(
                            "\nABORTED: Output ({:.2} MB) was larger than the original ({:.2} MB).",
                            actual_mb, file_size_mb
                        );
                        eprintln!(
                            "The bloated file was deleted. This video is already tightly compressed—\
                                 try a higher CRF (option 2 or 3) or Exact Target Size Mode."
                        );
                        continue;
                    }
                    //save success until after the check...
                    let saved_mb = file_size_mb - actual_mb;
                    let reduction_pct = (saved_mb / file_size_mb) * 100.0;
                    println!(
                        "\nSuccess! {:.2} MB -> {:.2} MB ({:.1}% smaller) at {}",
                        file_size_mb, actual_mb, reduction_pct, output_str
                    );
                    //then give the data saved tooltip.
                    total_compressed += saved_mb;
                    println!(
                        "Total Data Compressed This Session: {:.2} MB\n",
                        total_compressed
                    );
                } else {
                    eprintln!("ERROR: FFmpeg encountered an error during compression.");
                }

                //now ask if they want to continue.
                loops += 1;
                let choice = ending();
                match choice {
                    'Y' => continue,
                    'y' => continue,
                    _ => {
                        println!("Will not continue || Exiting...");
                        return;
                    }
                }
            }
            _ => {
                //any option other than 1
                //now separate the details to make it seem pretty.
                println!("--------------------------------------------------------------");
                println!("!!TIP!!: Do not go lower than 1 bit for audio, use 1k at lowest");
                let audio_bitraw = prompt_for_number(
                    "Enter Target audio quality in kb-\
                    DO NOT INPUT LOWER THAN 0.01",
                    128.0,
                );
                if audio_bitraw <= 0.001 {
                    eprintln!("FFMPEG WILL NOT WORK! Try again.");
                    continue;
                }
                // Prompt for target size
                let default_compression = (file_size_mb / 2.0).round();

                //let audio_bitrate = 128_000.0;
                let audio_bitrate = audio_bitraw * 1000.0;
                let min_bitrate = 1_000.1 + audio_bitrate;
                let output_bitrateaudio = format!("{:.0}", audio_bitrate);
                //now judge the bits
                let min_total_bits = min_bitrate * duration;
                let min_mb = min_total_bits / 8_388_608.0;
                println!(
                    "The MINIMUM compression for this video is {:.12} MB",
                    min_mb
                );
                let target_mb = prompt_for_number(
                    "Enter Target File Size in Megabytes (MB)",
                    default_compression,
                );
                if target_mb >= file_size_mb {
                    println!("!! You can't compress a file to be larger !!\n Retrying...");
                    continue;
                }
                // Target size in bits: MB * 8,388,608
                let target_bits = target_mb * 8388608.0;

                // Total bits per second
                let total_bitrate = target_bits / duration;

                // Reserve 128 kbps (128,000 bps) for the audio track
                //let audio_bitrate = 128_000.0;
                let video_bitrate = total_bitrate - audio_bitrate;

                //to help you see whatever might have gone wrong.
                println!(
                    "Target Bit Rate: {} must be HIGHER than 10_000 to work",
                    video_bitrate
                );
                if video_bitrate < 1_000.0 {
                    eprintln!(
                "ERROR: Target size is too small for a video of this length. Audio alone exceeds budget.
                \nTip: slightly increase target size until at least 1,000bps"
            );
                    continue;
                }

                let compression_factor = file_size_mb / target_mb;
                println!("\n\n!COMPRESSION FACTOR: {:.2}!\n", compression_factor);

                //give the output a file name too.
                // this reuses the string from earlier, just now it appends _compressed to the first name.
                filename.push_str("_Manual_Compressed");
                if loops > 0 {
                    let numloop = stringify!(loops);
                    filename.push_str(numloop);
                }
                // now choose where to put the video, once it WILL work.
                println!("Choose where to save the new video...");

                let output_path = match FileDialog::new()
                    .set_file_name(filename)
                    .add_filter("MP4 Video", &["mp4"])
                    .save_file()
                {
                    Some(path) => path,
                    None => {
                        eprintln!("No save location selected. Cancelled.");
                        return;
                    }
                };

                let mut output_str = output_path.to_string_lossy().to_string();

                if !output_str.to_lowercase().ends_with(".mp4") {
                    output_str.push_str(".mp4");
                }
                //Now process the video crazy style.
                //
                println!("Processing...");
                println!("Target Video Bitrate: {:.0} bps", video_bitrate);
                println!("Target Audio Bitrate: {:.0} bps", audio_bitrate);

                // 1. Format the numbers into Strings first so they live long enough for the vector
                let video_bitrate_str = format!("{:.0}", video_bitrate);
                let maxrate_str = format!("{:.0}", video_bitrate * 1.5);
                let bufsize_str = format!("{:.0}", video_bitrate * 2.0);

                // 2. Start building the universal arguments
                let mut ffmpeg_args = vec![
                    "-y", // Overwrite output automatically
                    "-i", &input_str,
                ];

                // 3. Apply the specific encoder and its unique proprietary flags
                match gpu_choice {
                    2 => ffmpeg_args.extend_from_slice(&[
                        "-c:v",
                        "h264_nvenc",
                        "-preset",
                        "p7",
                        "-tune",
                        "hq",
                    ]),
                    3 => {
                        ffmpeg_args.extend_from_slice(&["-c:v", "h264_amf", "-quality", "quality"])
                    }
                    4 => {
                        ffmpeg_args.extend_from_slice(&["-c:v", "h264_qsv", "-preset", "veryslow"])
                    }
                    5 => ffmpeg_args.extend_from_slice(&["-c:v", "h264_videotoolbox"]),
                    _ => {
                        // "veryslow" squeezes every possible byte out of libx264 (or swap to "libx265" for even smaller files)
                        ffmpeg_args.extend_from_slice(&["-c:v", "libx264", "-preset", "veryslow"]);
                    }
                }

                if video_bitrate < 15_000.0 {
                    println!("Maximum Crunch Mode: 72p @ 5 FPS");
                    ffmpeg_args.extend_from_slice(&["-vf", "scale=-2:72", "-r", "5"]);
                } else if video_bitrate < 80_000.0 {
                    println!("Heavy Compression Mode: 144p @ 10 FPS");
                    ffmpeg_args.extend_from_slice(&["-vf", "scale=-2:144", "-r", "10"]);
                } else if video_bitrate < 250_000.0 {
                    println!("Medium Compression Mode: 360p @ 24 FPS");
                    ffmpeg_args.extend_from_slice(&["-vf", "scale=-2:360", "-r", "24"]);
                }

                // 4. Attach video bitrate and dynamically scaled audio
                ffmpeg_args.extend_from_slice(&[
                    "-b:v",
                    &video_bitrate_str,
                    "-maxrate",
                    &maxrate_str,
                    "-bufsize",
                    &bufsize_str,
                ]);

                if audio_bitrate < 32_000.0 {
                    // Downmix to mono + 8 kHz so AAC can actually approach ultra-low bitrates
                    ffmpeg_args.extend_from_slice(&[
                        "-c:a",
                        "aac",
                        "-ac",
                        "1",
                        "-ar",
                        "8000",
                        "-b:a",
                        &output_bitrateaudio,
                    ]);
                } else {
                    ffmpeg_args.extend_from_slice(&["-c:a", "aac", "-b:a", &output_bitrateaudio]);
                }

                ffmpeg_args.push(&output_str);

                // 5. Execute FFmpeg by passing the complete vector slice
                let mut child = Command::new("ffmpeg")
                    .args(&ffmpeg_args)
                    .stdin(Stdio::null())
                    .spawn()
                    .expect("Failed to start FFmpeg process");

                let status = child.wait().expect("Failed to wait on FFmpeg process");
                let output_size = match get_file_size(&output_str) {
                    Ok(size) => size,
                    Err(e) => {
                        eprintln!("Error: {}", e);
                        return;
                    }
                }; //now the output size is actually accurate.
                if status.success() {
                    println!(
                        "\nSuccess! Video compressed to approximately {:.2} MB at {}",
                        output_size, output_str
                    );

                    total_compressed += file_size_mb - output_size;
                    println!(
                        "Total Data Compressed This Session:: {:.2} MB\n",
                        total_compressed
                    );
                    // loops += 1;
                } else {
                    eprintln!("ERROR: FFmpeg encountered an (unknown?) error during compression.");
                }
                //save space by making choice its own function.
                let choice = ending();
                match choice {
                    'Y' => continue,
                    'y' => continue,
                    _ => {
                        println!("Will not continue || Exiting...");
                        return;
                    }
                }
            }
        } //match
    } //loop
}

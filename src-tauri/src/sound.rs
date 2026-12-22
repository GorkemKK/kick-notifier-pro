use rodio::{Decoder, OutputStream, Sink};
use std::io::Cursor;

fn sound_bytes(name: &str) -> &'static [u8] {
    match name {
        "1.mp3" => include_bytes!("../assets/sounds/1.mp3"),
        "2.mp3" => include_bytes!("../assets/sounds/2.mp3"),
        "3.mp3" => include_bytes!("../assets/sounds/3.mp3"),
        "4.mp3" => include_bytes!("../assets/sounds/4.mp3"),
        "5.mp3" => include_bytes!("../assets/sounds/5.mp3"),
        "6.mp3" => include_bytes!("../assets/sounds/6.mp3"),
        "7.mp3" => include_bytes!("../assets/sounds/7.mp3"),
        "8.mp3" => include_bytes!("../assets/sounds/8.mp3"),
        "9.mp3" => include_bytes!("../assets/sounds/9.mp3"),
        "10.mp3" => include_bytes!("../assets/sounds/10.mp3"),
        "macemptytrash.mp3" => include_bytes!("../assets/sounds/macemptytrash.mp3"),
        _ => include_bytes!("../assets/sounds/1.mp3"),
    }
}

/// Plays an embedded sound on a short-lived thread and releases the audio device afterwards.
pub fn play_async(name: &str) -> std::thread::JoinHandle<()> {
    let bytes = sound_bytes(name);
    std::thread::spawn(move || {
        play_blocking_bytes(bytes);
    })
}

fn play_blocking_bytes(bytes: &'static [u8]) {
    let Ok((_stream, handle)) = OutputStream::try_default() else {
        return;
    };
    let Ok(sink) = Sink::try_new(&handle) else {
        return;
    };
    let Ok(source) = Decoder::new(Cursor::new(bytes)) else {
        return;
    };
    sink.append(source);
    sink.sleep_until_end();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_all_embedded_sounds() {
        let files = [
            "1.mp3",
            "2.mp3",
            "3.mp3",
            "4.mp3",
            "5.mp3",
            "6.mp3",
            "7.mp3",
            "8.mp3",
            "9.mp3",
            "10.mp3",
            "macemptytrash.mp3",
        ];
        for file in files {
            let res = Decoder::new(Cursor::new(sound_bytes(file)));
            assert!(res.is_ok(), "failed to decode {file}: {:?}", res.err());
        }
    }
}

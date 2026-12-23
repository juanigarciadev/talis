//! The sound of a clip being saved, the same on every system.

/// Two soft rising notes, as a WAV file: "done", not "something went wrong". Far below full volume.
pub fn wav() -> Vec<u8> {
    const RATE: u32 = 48_000;
    // G5 and then D6, a fifth up, the second over the tail of the first.
    let voice = |t: f64, pitch: f64| {
        if t < 0.0 {
            return 0.0;
        }
        // Comes in over 6 ms so that it does not click.
        let envelope = (t / 0.006).min(1.0) * (-t * 14.0).exp();
        let wave = |times: f64| (t * pitch * times * std::f64::consts::TAU).sin();
        (wave(1.0) + 0.2 * wave(2.0)) * envelope
    };
    let samples: Vec<i16> = (0..RATE * 2 / 5)
        .map(|i| {
            let t = f64::from(i) / f64::from(RATE);
            ((voice(t, 783.99) + voice(t - 0.09, 1174.66)) * 0.05 * f64::from(i16::MAX)) as i16
        })
        .collect();
    let data = samples.len() as u32 * 2;
    let mut wav = b"RIFF".to_vec();
    wav.extend((36 + data).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    // PCM, one channel.
    wav.extend([1u16, 1].map(u16::to_le_bytes).concat());
    wav.extend([RATE, RATE * 2].map(u32::to_le_bytes).concat());
    wav.extend([2u16, 16].map(u16::to_le_bytes).concat());
    wav.extend(b"data");
    wav.extend(data.to_le_bytes());
    wav.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
    wav
}

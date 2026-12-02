use rodio::{Decoder, OutputStream, Sink, Source};
use rodio::buffer::SamplesBuffer;
use std::io::Cursor;
use bytes::Bytes;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub struct AudioPlayer {
    sink: Arc<Mutex<Sink>>,
    _stream: OutputStream,
    decoded_audio: Arc<Mutex<Option<DecodedAudio>>>,
    play_state: Arc<Mutex<PlayState>>,
}

struct DecodedAudio {
    channels: u16,
    sample_rate: u32,
    samples: Arc<Vec<f32>>,
}

struct PlayState {
    is_playing: bool,
    base_offset: Duration,
    last_resumed: Option<Instant>,
}

#[allow(dead_code)]
impl AudioPlayer {
    pub fn new() -> Result<Self, String> {
        let (stream, stream_handle) = OutputStream::try_default().map_err(|e| e.to_string())?;
        let sink = Sink::try_new(&stream_handle).map_err(|e| e.to_string())?;
        
        Ok(Self {
            sink: Arc::new(Mutex::new(sink)),
            _stream: stream,
            decoded_audio: Arc::new(Mutex::new(None)),
            play_state: Arc::new(Mutex::new(PlayState {
                is_playing: false,
                base_offset: Duration::ZERO,
                last_resumed: None,
            })),
        })
    }

    pub fn play_bytes(&self, bytes: Bytes) -> Result<Duration, String> {
        let cursor = Cursor::new(bytes);
        let decoder = Decoder::new(cursor).map_err(|e| format!("Decode error: {}", e))?;
        
        let channels = decoder.channels();
        let sample_rate = decoder.sample_rate();
        let samples: Vec<f32> = decoder.convert_samples().collect();
        let duration = if channels > 0 && sample_rate > 0 {
            Duration::from_secs_f64((samples.len() as f64) / (channels as f64 * sample_rate as f64))
        } else {
            Duration::ZERO
        };
        let samples_arc = Arc::new(samples);

        *self.decoded_audio.lock().unwrap() = Some(DecodedAudio {
            channels,
            sample_rate,
            samples: samples_arc.clone(),
        });

        let source = SamplesBuffer::new(channels, sample_rate, (*samples_arc).clone());
        let sink = self.sink.lock().map_err(|e| e.to_string())?;
        sink.stop();
        sink.append(source);
        sink.play();

        let mut state = self.play_state.lock().unwrap();
        state.is_playing = true;
        state.base_offset = Duration::ZERO;
        state.last_resumed = Some(Instant::now());
        Ok(duration)
    }

    pub fn get_duration(&self) -> Option<Duration> {
        let audio_guard = self.decoded_audio.lock().unwrap();
        audio_guard.as_ref().map(|a| {
            if a.channels > 0 && a.sample_rate > 0 {
                let secs = (a.samples.len() as f64) / (a.channels as f64 * a.sample_rate as f64);
                Duration::from_secs_f64(secs)
            } else {
                Duration::ZERO
            }
        })
    }

    pub fn replay_current(&self) -> Result<(), String> {
        self.seek_to(Duration::ZERO)
    }

    pub fn seek_to(&self, pos: Duration) -> Result<(), String> {
        let audio_guard = self.decoded_audio.lock().unwrap();
        if let Some(ref audio) = *audio_guard {
            let total_samples = audio.samples.len();
            let sample_offset = (pos.as_secs_f64() * audio.sample_rate as f64 * audio.channels as f64) as usize;
            
            let aligned_offset = (sample_offset / audio.channels as usize) * audio.channels as usize;
            let clamped_offset = aligned_offset.min(total_samples);

            let remaining_samples: Vec<f32> = audio.samples[clamped_offset..].to_vec();
            let source = SamplesBuffer::new(audio.channels, audio.sample_rate, remaining_samples);

            let sink = self.sink.lock().map_err(|e| e.to_string())?;
            sink.stop();
            sink.append(source);
            sink.play();

            let mut state = self.play_state.lock().unwrap();
            state.is_playing = true;
            state.base_offset = pos;
            state.last_resumed = Some(Instant::now());
            Ok(())
        } else {
            Err("No audio loaded to seek".to_string())
        }
    }

    pub fn get_pos(&self) -> Duration {
        let state = self.play_state.lock().unwrap();
        if !state.is_playing {
            return state.base_offset;
        }
        if let Some(last) = state.last_resumed {
            state.base_offset + last.elapsed()
        } else {
            state.base_offset
        }
    }

    pub fn pause(&self) {
        if let Ok(sink) = self.sink.lock() {
            sink.pause();
        }
        let mut state = self.play_state.lock().unwrap();
        if state.is_playing {
            if let Some(last) = state.last_resumed {
                state.base_offset += last.elapsed();
            }
            state.is_playing = false;
            state.last_resumed = None;
        }
    }

    pub fn resume(&self) {
        let is_empty = self.is_empty();
        if is_empty {
            let _ = self.replay_current();
        } else {
            if let Ok(sink) = self.sink.lock() {
                sink.play();
            }
            let mut state = self.play_state.lock().unwrap();
            state.is_playing = true;
            state.last_resumed = Some(Instant::now());
        }
    }

    pub fn stop(&self) {
        if let Ok(sink) = self.sink.lock() {
            sink.stop();
        }
        let mut state = self.play_state.lock().unwrap();
        state.is_playing = false;
        state.base_offset = Duration::ZERO;
        state.last_resumed = None;
    }

    pub fn set_volume(&self, volume: f32) {
        let clamped = volume.clamp(0.0, 1.0);
        let perceptual = clamped * clamped;
        if let Ok(sink) = self.sink.lock() {
            sink.set_volume(perceptual);
        }
    }

    pub fn is_empty(&self) -> bool {
        if let Ok(sink) = self.sink.lock() {
            sink.empty()
        } else {
            true
        }
    }
}

let audioCtx = null;

function ctx() {
  const Ctor = window.AudioContext || window.webkitAudioContext;
  if (!Ctor) return null;
  if (!audioCtx) audioCtx = new Ctor();
  if (audioCtx.state === "suspended") {
    audioCtx.resume().catch(() => {});
  }
  return audioCtx;
}

function playTone(freq, type, durationSec, gainPeak) {
  try {
    const c = ctx();
    if (!c) return;
    const osc = c.createOscillator();
    const gain = c.createGain();
    osc.type = type;
    osc.frequency.setValueAtTime(freq, c.currentTime);
    gain.gain.setValueAtTime(gainPeak, c.currentTime);
    gain.gain.exponentialRampToValueAtTime(0.001, c.currentTime + durationSec);
    osc.connect(gain);
    gain.connect(c.destination);
    osc.start();
    osc.stop(c.currentTime + durationSec);
  } catch {
    // Audio bersifat fail-silent bila host tanpa perangkat suara.
  }
}

export function playSuccess() {
  playTone(587.33, "sine", 0.18, 0.12);
}

export function playError() {
  playTone(180, "triangle", 0.26, 0.16);
}

const SAMPLE_RATE = 48_000;
const BUFFER_AHEAD = 0.055;
const START_LEAD = 0.010;

// Render a short stereo queue from the same mixer used on desktop. Each
// AudioBufferSourceNode plays exactly once, contiguous with the previous one.
export class AudioPlayer {
    constructor() {
        this.Context = globalThis.AudioContext || globalThis.webkitAudioContext;
        this.context = null;
        this.sources = new Set();
        this.nextTime = 0;
        this.lastPump = null;
        this.paused = false;
        this.closed = false;
    }

    get rate() {
        return this.Context ? SAMPLE_RATE : 0;
    }

    resume() {
        if (this.closed || !this.Context) return;
        this.paused = false;
        this.lastPump = null;
        if (!this.context) {
            try {
                this.context = new this.Context({ sampleRate: SAMPLE_RATE, latencyHint: "interactive" });
            } catch (_) {
                // Let the browser resample the AudioBuffers if it cannot use 48 kHz.
                try {
                    this.context = new this.Context();
                } catch (_) {
                    return;
                }
            }
        }
        if (this.context.state !== "running") {
            try {
                this.context.resume().catch(() => {});
            } catch (_) {
                // Another user gesture may unlock the context later.
            }
        }
    }

    pump(instance) {
        if (this.closed || this.paused || !this.rate) return;
        const now = performance.now();
        const elapsed = this.lastPump === null ? 0 : Math.min(50, now - this.lastPump);
        this.lastPump = now;
        const context = this.context;
        if (!context || context.state !== "running") {
            if (this.sources.size) this.clearQueue();
            // Advance the mixer while sound is blocked, so old effects do not
            // accumulate to be played together after an autoplay unlock.
            const frames = Math.round(elapsed * SAMPLE_RATE / 1000);
            if (frames > 0) instance.audio(frames);
            return;
        }

        const currentTime = context.currentTime;
        const startTime = this.nextTime > currentTime ? this.nextTime : currentTime + START_LEAD;
        const frames = Math.floor((currentTime + BUFFER_AHEAD - startTime) * SAMPLE_RATE);
        if (frames < 128) return;
        const samples = instance.audio(frames);
        if (samples.length !== frames * 2) return;

        let source = null;
        try {
            const buffer = context.createBuffer(2, frames, SAMPLE_RATE);
            const left = buffer.getChannelData(0);
            const right = buffer.getChannelData(1);
            // Recover from a late frame by starting a fresh, short queue.
            // Fade in only after a gap; contiguous chunks keep the mixer waveform.
            const restart = this.nextTime <= context.currentTime;
            const fadeFrames = restart ? Math.min(128, frames) : 0;
            for (let i = 0; i < frames; i++) {
                const gain = i < fadeFrames ? i / fadeFrames : 1;
                left[i] = samples[2 * i] * gain;
                right[i] = samples[2 * i + 1] * gain;
            }
            source = context.createBufferSource();
            source.buffer = buffer;
            source.connect(context.destination);
            source.onended = () => {
                this.sources.delete(source);
                source.disconnect();
            };
            const start = this.nextTime > context.currentTime
                ? this.nextTime : context.currentTime + START_LEAD;
            source.start(start);
            this.sources.add(source);
            this.nextTime = start + frames / SAMPLE_RATE;
        } catch (_) {
            if (source) {
                source.onended = null;
                source.disconnect();
            }
            // Audio failure must not stop gameplay; the next frame can retry.
        }
    }

    clearQueue() {
        for (const source of this.sources) {
            source.onended = null;
            try { source.stop(); } catch (_) {}
            source.disconnect();
        }
        this.sources.clear();
        this.nextTime = 0;
    }

    suspend() {
        this.paused = true;
        this.lastPump = null;
        this.clearQueue();
        if (this.context && this.context.state !== "closed") {
            try { this.context.suspend().catch(() => {}); } catch (_) {}
        }
    }

    close() {
        this.closed = true;
        this.paused = true;
        this.clearQueue();
        if (this.context && this.context.state !== "closed") {
            try { this.context.close().catch(() => {}); } catch (_) {}
        }
        this.context = null;
    }
}

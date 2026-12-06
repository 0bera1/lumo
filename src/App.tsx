import { useEffect, useRef, useState, type CSSProperties } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import "./App.css";

type Schedule = { start: string; end: string };

type AppState = {
  brightness: number;
  night_on: boolean;
  kelvin: number;
  min_kelvin: number;
  schedule: Schedule | null;
};

const NEUTRAL_K = 6500;
const WARMEST_K = 2700;
const DEFAULT_SCHEDULE: Schedule = { start: "22:00", end: "07:00" };

function Toggle(props: { on: boolean; label: string; onChange: (on: boolean) => void }) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={props.on}
      aria-label={props.label}
      className={`toggle ${props.on ? "on" : ""}`}
      onClick={() => props.onChange(!props.on)}
    >
      <span className="knob" />
    </button>
  );
}

function fill(value: number, min: number, max: number) {
  return { "--fill": `${((value - min) / Math.max(1, max - min)) * 100}%` } as CSSProperties;
}

export default function App() {
  const [state, setState] = useState<AppState | null>(null);
  // Remembers the last times while the schedule is switched off.
  const [times, setTimes] = useState<Schedule>(DEFAULT_SCHEDULE);
  // While a slider is held, ignore its echoed value so in-flight events don't make it jump.
  const dragging = useRef<"brightness" | "kelvin" | null>(null);

  useEffect(() => {
    invoke<AppState>("get_state").then(setState);
    const unlisten = listen<AppState>("state-changed", (e) =>
      setState((prev) => {
        const next = { ...e.payload };
        if (prev && dragging.current === "brightness") next.brightness = prev.brightness;
        if (prev && dragging.current === "kelvin") next.kelvin = Math.max(prev.kelvin, next.min_kelvin);
        return next;
      }),
    );
    const release = () => (dragging.current = null);
    window.addEventListener("pointerup", release);
    return () => {
      unlisten.then((f) => f());
      window.removeEventListener("pointerup", release);
    };
  }, []);

  useEffect(() => {
    if (state?.schedule) setTimes(state.schedule);
  }, [state?.schedule]);

  if (!state) return null;

  const setBrightness = (value: number) => {
    setState({ ...state, brightness: value });
    invoke("set_brightness", { value });
  };
  const setKelvin = (value: number) => {
    setState({ ...state, kelvin: value });
    invoke("set_kelvin", { value });
  };
  const setNight = (on: boolean) => invoke("set_night_mode", { on });
  const setSchedule = (schedule: Schedule | null) => invoke("set_schedule", { schedule });
  const changeTime = (key: keyof Schedule, value: string) => {
    const next = { ...times, [key]: value };
    setTimes(next);
    if (state.schedule && next.start && next.end) setSchedule(next);
  };

  return (
    <main className="panel">
      <section>
        <div className="row">
          <span className="label">Parlaklık</span>
          <span className="value">{state.brightness}</span>
        </div>
        <input
          type="range"
          min={0}
          max={100}
          value={state.brightness}
          style={fill(state.brightness, 0, 100)}
          onPointerDown={() => (dragging.current = "brightness")}
          onChange={(e) => setBrightness(Number(e.target.value))}
          aria-label="Parlaklık"
        />
      </section>

      <section className="row">
        <span className="label">Gece modu</span>
        <Toggle on={state.night_on} label="Gece modu" onChange={setNight} />
      </section>

      <section className={state.night_on ? "" : "disabled"}>
        <div className="row">
          <span className="label">Sıcaklık</span>
          <span className="value">{state.kelvin} K</span>
        </div>
        <input
          type="range"
          className="warm"
          min={state.min_kelvin}
          max={NEUTRAL_K}
          step={100}
          value={state.kelvin}
          disabled={!state.night_on}
          style={fill(state.kelvin, state.min_kelvin, NEUTRAL_K)}
          onPointerDown={() => (dragging.current = "kelvin")}
          onChange={(e) => setKelvin(Number(e.target.value))}
          aria-label="Sıcaklık"
        />
        <div className="row scale">
          <span>Sıcak</span>
          <span>Nötr</span>
        </div>
        {state.min_kelvin > WARMEST_K && (
          <p className="note">
            Windows {state.min_kelvin} K altını reddediyor. Daha sıcak tonlar için
            <code>HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ICM</code> altında
            <code>GdiIcmGammaRange</code> = 256 (DWORD) ekleyip oturumu kapatıp açın (yönetici gerekir).
          </p>
        )}
      </section>

      <section>
        <div className="row">
          <span className="label">Otomatik gece modu</span>
          <Toggle
            on={state.schedule !== null}
            label="Otomatik gece modu"
            onChange={(on) => setSchedule(on ? times : null)}
          />
        </div>
        {state.schedule && (
          <div className="row times">
            <input type="time" value={times.start} onChange={(e) => changeTime("start", e.target.value)} aria-label="Başlangıç" />
            <span>–</span>
            <input type="time" value={times.end} onChange={(e) => changeTime("end", e.target.value)} aria-label="Bitiş" />
          </div>
        )}
      </section>

      <p className="hint">Windows Gece Işığı açıksa etkiler üst üste biner; birini kullan.</p>
    </main>
  );
}

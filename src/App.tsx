import { useEffect, useRef, useState, type CSSProperties } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { LANGUAGES, t, type Language } from "./i18n";
import "./App.css";

type Schedule = { start: string; end: string };

type AppState = {
  language: Language;
  brightness: number;
  night_on: boolean;
  kelvin: number;
  min_kelvin: number;
  schedule: Schedule | null;
  update_version: string | null;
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
  const [version, setVersion] = useState("");
  const [updating, setUpdating] = useState<"idle" | "running" | "failed">("idle");
  // Remembers the last times while the schedule is switched off.
  const [times, setTimes] = useState<Schedule>(DEFAULT_SCHEDULE);
  // While a slider is held, ignore its echoed value so in-flight events don't make it jump.
  const dragging = useRef<"brightness" | "kelvin" | null>(null);

  useEffect(() => {
    invoke<AppState>("get_state").then(setState);
    getVersion().then(setVersion);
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

  useEffect(() => {
    if (state) document.documentElement.lang = state.language;
  }, [state?.language]);

  if (!state) return null;
  const s = t(state.language);

  const setBrightness = (value: number) => {
    setState({ ...state, brightness: value });
    invoke("set_brightness", { value });
  };
  const setKelvin = (value: number) => {
    setState({ ...state, kelvin: value });
    invoke("set_kelvin", { value });
  };
  const setLanguage = (language: Language) => {
    setState({ ...state, language });
    invoke("set_language", { language });
  };
  const installUpdate = () => {
    setUpdating("running");
    // On success the installer closes and relaunches the app.
    invoke("install_update").catch(() => setUpdating("failed"));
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
      <header className="row top">
        <span className="version">
          {s.version}: {version}
        </span>
        <div className="lang" role="radiogroup" aria-label="Language">
          {LANGUAGES.map((l) => (
            <button
              key={l.code}
              type="button"
              role="radio"
              aria-checked={state.language === l.code}
              className={state.language === l.code ? "active" : ""}
              onClick={() => setLanguage(l.code)}
            >
              {l.label}
            </button>
          ))}
        </div>
      </header>

      <section>
        <div className="row">
          <span className="label">{s.brightness}</span>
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
          aria-label={s.brightness}
        />
      </section>

      <section className="row">
        <span className="label">{s.nightMode}</span>
        <Toggle on={state.night_on} label={s.nightMode} onChange={setNight} />
      </section>

      <section className={state.night_on ? "" : "disabled"}>
        <div className="row">
          <span className="label">{s.temperature}</span>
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
          aria-label={s.temperature}
        />
        <div className="row scale">
          <span>{s.warm}</span>
          <span>{s.neutral}</span>
        </div>
        {state.min_kelvin > WARMEST_K && (
          <p
            className="note"
            title={`HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\ICM\nGdiIcmGammaRange (${s.gammaFix})`}
          >
            {s.gammaLimit(state.min_kelvin)}
          </p>
        )}
      </section>

      <section>
        <div className="row">
          <span className="label">{s.autoNight}</span>
          <Toggle
            on={state.schedule !== null}
            label={s.autoNight}
            onChange={(on) => setSchedule(on ? times : null)}
          />
        </div>
        {state.schedule && (
          <div className="row times">
            <input type="time" value={times.start} onChange={(e) => changeTime("start", e.target.value)} aria-label={s.start} />
            <span>–</span>
            <input type="time" value={times.end} onChange={(e) => changeTime("end", e.target.value)} aria-label={s.end} />
          </div>
        )}
      </section>

      {state.update_version ? (
        <div className="update" role="status">
          <span>{updating === "failed" ? s.updateFailed : s.updateAvailable(state.update_version)}</span>
          <button type="button" disabled={updating === "running"} onClick={installUpdate}>
            {updating === "running" ? s.updating : s.updateNow}
          </button>
        </div>
      ) : (
        <p className="hint">{s.hint}</p>
      )}
    </main>
  );
}

export type Language = "tr" | "en";

export const LANGUAGES: { code: Language; label: string }[] = [
  { code: "tr", label: "Türkçe" },
  { code: "en", label: "English" },
];

const strings = {
  tr: {
    version: "Sürüm",
    brightness: "Parlaklık",
    nightMode: "Gece modu",
    temperature: "Sıcaklık",
    warm: "Sıcak",
    neutral: "Nötr",
    autoNight: "Otomatik gece modu",
    start: "Başlangıç",
    end: "Bitiş",
    gammaLimit: (k: number) =>
      `Windows ${k} K altına izin vermiyor. Daha sıcak tonlar için GdiIcmGammaRange kayıt defteri ayarı gerekir.`,
    gammaFix: "DWORD, 256 yapın; yönetici + oturumu kapatıp açma gerekir.",
    hint: "Windows Gece Işığı açıksa etkiler üst üste biner; birini kullan.",
    updateAvailable: (v: string) => `Yeni sürüm hazır: ${v}`,
    updateNow: "Güncelle",
    updating: "Güncelleniyor…",
    updateFailed: "Güncelleme başarısız oldu.",
  },
  en: {
    version: "Version",
    brightness: "Brightness",
    nightMode: "Night mode",
    temperature: "Temperature",
    warm: "Warm",
    neutral: "Neutral",
    autoNight: "Automatic night mode",
    start: "Start",
    end: "End",
    gammaLimit: (k: number) =>
      `Windows blocks values below ${k} K. Warmer tones need the GdiIcmGammaRange registry tweak.`,
    gammaFix: "DWORD, set to 256; requires admin and signing out.",
    hint: "If Windows Night Light is on, the effects stack; use only one.",
    updateAvailable: (v: string) => `New version available: ${v}`,
    updateNow: "Update",
    updating: "Updating…",
    updateFailed: "Update failed.",
  },
};

export type Strings = (typeof strings)["tr"];

export function t(lang: Language): Strings {
  return strings[lang] ?? strings.tr;
}

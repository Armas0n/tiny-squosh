export const themes = [
  { value: 'light', label: 'Light' },
  { value: 'dark', label: 'Dark' },
  { value: 'warm', label: 'Warm' },
] as const;

export type Appearance = { theme: (typeof themes)[number]['value']; fontSize: number };
export const minFontSize = 12;
export const maxFontSize = 22;
export const appearanceKey = 'tinysquosh.appearance';

export function readAppearance(): Appearance {
  const defaults: Appearance = { theme: 'light', fontSize: 16 };
  try {
    const saved: Partial<Appearance> | null = JSON.parse(localStorage.getItem(appearanceKey) ?? 'null');
    const theme = themes.find((option) => option.value === saved?.theme)?.value ?? defaults.theme;
    const size = saved?.fontSize;
    const fontSize =
      typeof size === 'number' && Number.isInteger(size) && size >= minFontSize && size <= maxFontSize
        ? size
        : defaults.fontSize;
    return { theme, fontSize };
  } catch {
    return defaults;
  }
}

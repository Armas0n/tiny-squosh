import { describe, expect, test } from 'bun:test';
import { settingsEqual } from '../../src/format';
import { defaults } from '../../src/types';

describe('settings comparison', () => {
  test('transport object key order never creates an unsaved draft', () => {
    const transported = {
      metadata: defaults.metadata,
      height: null,
      quality: null,
      lockAspect: true,
      width: null,
      format: null,
    };
    expect(settingsEqual(defaults, transported)).toBe(true);
  });
  test('each encoding option makes a meaningful difference', () => {
    expect(settingsEqual(defaults, { ...defaults, quality: 20 })).toBe(false);
    expect(settingsEqual(defaults, { ...defaults, format: 'webp' })).toBe(false);
    expect(settingsEqual(defaults, { ...defaults, width: 600 })).toBe(false);
    expect(settingsEqual(defaults, { ...defaults, height: 400 })).toBe(false);
    expect(settingsEqual(defaults, { ...defaults, lockAspect: false })).toBe(false);
    expect(settingsEqual(defaults, { ...defaults, metadata: 'colorProfile' })).toBe(false);
  });
});

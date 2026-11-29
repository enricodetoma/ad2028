import { describe, expect, it } from 'vitest';
import { EMBLEM_KEYS, ICON_KEYS } from './art';
import { RESOURCE_KEYS, SUPERPOWER_KEYS } from './protocol';

describe('art coverage', () => {
  it('has an emblem for every superpower and an icon for every resource', () => {
    expect([...EMBLEM_KEYS].sort()).toEqual([...SUPERPOWER_KEYS].sort());
    expect([...ICON_KEYS].sort()).toEqual([...RESOURCE_KEYS].sort());
  });
});

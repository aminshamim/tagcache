import { describe, it, expect } from 'vitest';
import { formatDuration, formatBytes, prettyValue, keyMatcher, timeAgo } from '../utils/format';

describe('format', () => {
  it('formats lifetimes', () => {
    expect(formatDuration(null)).toBe('Never');
    expect(formatDuration(0)).toBe('Expired');
    expect(formatDuration(47604)).toBe('47s');
    expect(formatDuration(3_600_000)).toBe('1h');
    expect(formatDuration(3_725_000)).toBe('1h 2m');
    expect(formatDuration(90_000_000)).toBe('1d 1h');
    expect(timeAgo(1000, 1000 + 3_725_000)).toBe('1h ago');
  });
  it('formats sizes', () => {
    expect(formatBytes(230)).toBe('230 B');
    expect(formatBytes(2048)).toBe('2.0 KB');
  });
  it('detects JSON values', () => {
    expect(prettyValue('{"a":1}')).toEqual({ text: '{\n  "a": 1\n}', isJson: true });
    expect(prettyValue('hello')).toEqual({ text: 'hello', isJson: false });
    expect(prettyValue('42')).toEqual({ text: '42', isJson: false });
  });
  it('matches keys', () => {
    expect(keyMatcher('POST')('post-14')).toBe(true);
    expect(keyMatcher('user:*')('user:5')).toBe(true);
    expect(keyMatcher('user:?')('user:55')).toBe(false);
    expect(keyMatcher('a.b')('axb')).toBe(false);
  });
});

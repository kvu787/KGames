'use strict';

// Exact HSV positions of 24-bit sRGB colors, and snapping to them.
//
// A picker position is (h, s, v): h is the hue in degrees, in [0, 360], where 0 is the bottom of the
// hue slider and 360 is the top (both are red); s and v are in [0, 1].
//
// Every 24-bit color (r, g, b), each channel an integer in [0, 255], is exactly one triple of
// integers (m, c, j):
//
//   m = max(r, g, b)               v = m / 255
//   c = m - min(r, g, b)           s = c / m          (any s when m = 0: black)
//   j = hue index in [0, 6c)       h = 60 * j / c     (any h when c = 0: grays)
//
// So for a given m and c > 0, the exact hues are every multiple of 60 / c degrees, and every
// (m, c, j) with 0 <= c <= m <= 255 is a valid color. j = 6c is the same color as j = 0, shown at the
// top of the hue slider instead of the bottom.

const ColorMath = (() => {
  // Converts a picker position to sRGB channels as floats in [0, 1].
  function hsvToRgbFloat(h, s, v) {
    const sextant = (((h % 360) + 360) % 360) / 60;
    const k = Math.floor(sextant);
    const f = sextant - k;
    const p = v * (1 - s);
    const q = v * (1 - s * f);
    const t = v * (1 - s * (1 - f));
    switch (k) {
      case 0: return [v, t, p];
      case 1: return [q, v, p];
      case 2: return [p, v, t];
      case 3: return [p, q, v];
      case 4: return [t, p, v];
      default: return [v, p, q];
    }
  }

  // Converts integers (m, c, j) to a 24-bit color. j may be 6c, which is the same color as 0.
  function mcjToRgb(m, c, j) {
    if (c === 0) {
      return [m, m, m];
    }
    const jj = j % (6 * c);
    const k = Math.floor(jj / c);
    const f = jj - k * c;
    const lo = m - c;
    switch (k) {
      case 0: return [m, lo + f, lo];
      case 1: return [m - f, m, lo];
      case 2: return [lo, m, lo + f];
      case 3: return [lo, m - f, m];
      case 4: return [lo + f, lo, m];
      default: return [m, lo, m - f];
    }
  }

  // Converts a 24-bit color to integers (m, c, j), with j in [0, 6c). j is 0 for grays.
  function rgbToMcj(r, g, b) {
    const m = Math.max(r, g, b);
    const c = m - Math.min(r, g, b);
    if (c === 0) {
      return { m, c, j: 0 };
    }
    let j;
    if (r === m) {
      j = g - b;
    } else if (g === m) {
      j = 2 * c + b - r;
    } else {
      j = 4 * c + r - g;
    }
    if (j < 0) {
      j += 6 * c;
    }
    return { m, c, j };
  }

  // Returns the exact picker position of a 24-bit color. Where the color leaves the hue or the
  // saturation free (grays and black), it keeps the one from prev, so that the handle stays put. It
  // puts a hue of 0 at the top of the slider, as 360, when prev is in the slider's upper half.
  function positionForRgb(rgb, prev) {
    const { m, c, j } = rgbToMcj(rgb[0], rgb[1], rgb[2]);
    const v = m / 255;
    const s = m === 0 ? prev.s : c / m;
    let h;
    if (c === 0) {
      h = prev.h;
    } else if (j === 0 && prev.h > 180) {
      h = 360;
    } else {
      h = (60 * j) / c;
    }
    return { h, s, v };
  }

  // Distance between two picker positions, in units of the picker's height. The hue slider is as
  // tall as the SV square, so this is how far the two handles move, together, in the picker.
  function pickerDistance(a, b) {
    return Math.sqrt(pickerDistanceSquared(a, b));
  }

  function pickerDistanceSquared(a, b) {
    const dh = (a.h - b.h) / 360;
    const ds = a.s - b.s;
    const dv = a.v - b.v;
    return dh * dh + ds * ds + dv * dv;
  }

  // Snaps to the exact 24-bit color whose picker position is nearest, so that the handles move as
  // little as possible. It tries each m and c, and for each, the nearest exact hue, which is
  // round(h * c / 60) * 60 / c, so the result is exact.
  //
  // It starts from the color that rounding RGB gives, which is always close, so that it can skip
  // every m, and every c, too far away to beat it. That leaves about 250 of the 32,895 pairs of m
  // and c to try, on average.
  function snapToNearestPosition(pos) {
    const { h, s, v } = pos;
    let best = snapToNearestRgb(pos);
    let bestD2 = pickerDistanceSquared(pos, best);
    // Black: v = 0, with s and h left as they are. The loop below starts at m = 1, so it doesn't
    // try black, which can be nearer than the RGB-rounded color in dark areas.
    if (v * v < bestD2) {
      bestD2 = v * v;
      best = { rgb: [0, 0, 0], h, s, v: 0 };
    }
    for (let m = 1; m <= 255; m++) {
      const vm = m / 255;
      const dv = v - vm;
      const dv2 = dv * dv;
      if (dv2 >= bestD2) {
        continue;
      }
      for (let c = 0; c <= m; c++) {
        const sc = c / m;
        const ds = s - sc;
        const dvs2 = dv2 + ds * ds;
        if (dvs2 >= bestD2) {
          continue;
        }
        if (c === 0) {
          // Gray: h is left as it is.
          bestD2 = dvs2;
          best = { rgb: [m, m, m], h, s: 0, v: vm };
          continue;
        }
        const j = Math.round((h * c) / 60);
        const hj = (60 * j) / c;
        const dh = (h - hj) / 360;
        const d2 = dvs2 + dh * dh;
        if (d2 < bestD2) {
          bestD2 = d2;
          best = { rgb: mcjToRgb(m, c, j), h: hj, s: sc, v: vm };
        }
      }
    }
    return best;
  }

  // Snaps to the 24-bit color nearest in sRGB, by rounding each channel, and moves the handles to
  // that color's exact position.
  function snapToNearestRgb(pos) {
    const rgb = hsvToRgbFloat(pos.h, pos.s, pos.v).map((x) => Math.round(x * 255));
    return { rgb, ...positionForRgb(rgb, pos) };
  }

  function rgbToHex(rgb) {
    return '#' + rgb.map((x) => x.toString(16).padStart(2, '0')).join('');
  }

  // Parses "#rrggbb" or "rrggbb". Returns null if it isn't one.
  function hexToRgb(text) {
    const match = /^\s*#?([0-9a-f]{6})\s*$/i.exec(text);
    if (match === null) {
      return null;
    }
    const n = parseInt(match[1], 16);
    return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
  }

  return {
    hsvToRgbFloat,
    mcjToRgb,
    rgbToMcj,
    positionForRgb,
    pickerDistance,
    snapToNearestPosition,
    snapToNearestRgb,
    rgbToHex,
    hexToRgb,
  };
})();

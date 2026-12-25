import type { Stroke } from './key-input'

// AppKit virtual positions, independent of the host's text and input method.
export type GlobalKey = [position: number, control: boolean, option: boolean, shift: boolean, command: boolean]

const positions: Record<number, [string, string]> = {
  24: ['Equal', '='],
  27: ['Minus', '-'],
  30: ['BracketRight', ']'],
  33: ['BracketLeft', '['],
  36: ['Enter', '↩'],
  39: ['Quote', "'"],
  41: ['Semicolon', ';'],
  42: ['Backslash', '\\'],
  43: ['Comma', ','],
  44: ['Slash', '/'],
  47: ['Period', '.'],
  48: ['Tab', '⇥'],
  49: ['Space', '␣'],
  50: ['Backquote', '`'],
  51: ['Backspace', '⌫'],
  53: ['Escape', '⎋'],
  115: ['Home', '↖'],
  116: ['PageUp', '⇞'],
  117: ['Delete', '⌦'],
  119: ['End', '↘'],
  121: ['PageDown', '⇟'],
  123: ['ArrowLeft', '←'],
  124: ['ArrowRight', '→'],
  125: ['ArrowDown', '↓'],
  126: ['ArrowUp', '↑'],
}

function row(keys: string, offsets: number[]) {
  for (const [i, position] of offsets.entries()) {
    const key = keys[i]!
    positions[position] = [`${/\d/.test(key) ? 'Digit' : 'Key'}${key}`, key]
  }
}

row('1234567890', [18, 19, 20, 21, 23, 22, 26, 28, 25, 29])
row('QWERTYUIOP', [12, 13, 14, 15, 17, 16, 32, 34, 31, 35])
row('ASDFGHJKL', [0, 1, 2, 3, 5, 4, 38, 40, 37])
row('ZXCVBNM', [6, 7, 8, 9, 11, 45, 46])
const functionKeys = [122, 120, 99, 118, 96, 97, 98, 100, 101, 109, 103, 111]
for (const [i, position] of functionKeys.entries()) {
  const name = `F${i + 1}`
  positions[position] = [name, name]
}

// IMEs can replace KeyboardEvent.key with "Process" while keeping the same
// physical code. Use the same US key names as the native monitor.
const labelsByCode = new Map(Object.values(positions))
export function physicalLabel(code: string) {
  return labelsByCode.get(code)
}

// No text property: an external press replaces the last visual instead of
// entering the app-local text accumulator.
export function globalStroke([position, control, option, shift, command]: GlobalKey): Stroke | null {
  const key = positions[position]
  const modifier = [54, 55, 56, 58, 59, 60, 61, 62].includes(position)
  if (!key && !modifier) {
    return null
  }
  const down = [
    control && [position === 62 ? 'ControlRight' : 'ControlLeft', '⌃'],
    option && [position === 61 ? 'AltRight' : 'AltLeft', '⌥'],
    shift && [position === 60 ? 'ShiftRight' : 'ShiftLeft', '⇧'],
    command && [position === 54 ? 'MetaRight' : 'MetaLeft', '⌘'],
    key,
  ].filter((pair): pair is string[] => !!pair)
  return { codes: down.map(pair => pair[0]!), labels: down.map(pair => pair[1]!) }
}

// HHKB Professional US. Each row is 15 units, including the gaps on the bottom row.
type Key = [code: string, width?: number, grey?: boolean]
const grey = (code: string, width = 1): Key => [code, width, true]
const letters = (keys: string): Key[] => Array.from(keys, key => [`Key${key}`])
const numbers: Key[] = Array.from('1234567890', key => [`Digit${key}`])
const rows: Key[][] = [
  [grey('Escape'), ...numbers, ['Minus'], ['Equal'], ['Backslash'], ['Backquote']],
  [grey('Tab', 1.5), ...letters('QWERTYUIOP'), ['BracketLeft'], ['BracketRight'], grey('Backspace', 1.5)],
  [grey('ControlLeft', 1.75), ...letters('ASDFGHJKL'), ['Semicolon'], ['Quote'], grey('Enter', 2.25)],
  [grey('ShiftLeft', 2.25), ...letters('ZXCVBNM'), ['Comma'], ['Period'], ['Slash'], grey('ShiftRight', 1.75), grey('Fn')],
  [['', 1.5], grey('AltLeft'), grey('MetaLeft', 1.5), ['Space', 6], grey('MetaRight', 1.5), grey('AltRight'), ['', 2.5]],
]

const layer: Record<string, string> = {
  ArrowLeft: 'Semicolon',
  ArrowRight: 'Quote',
  ArrowUp: 'BracketLeft',
  ArrowDown: 'Slash',
  CapsLock: 'Tab',
  Delete: 'Backquote',
  Home: 'KeyK',
  End: 'Comma',
  PageUp: 'KeyL',
  PageDown: 'Period',
  ...Object.fromEntries([...numbers, ['Minus'], ['Equal']].map(([code], i) => [`F${i + 1}`, code])),
}

export function Hhkb({ codes }: { codes: string[] }) {
  const down = new Set(codes.flatMap((code) => {
    if (layer[code]) {
      return ['Fn', layer[code]]
    }
    return [code === 'ControlRight' ? 'ControlLeft' : code]
  }))
  return (
    <div className="assistant-hhkb" role="img" aria-label="HHKB Professional US">
      {rows.map(row => (
        <div className="assistant-hhkb-row" key={row[0]![0]}>
          {row.map(([code, width = 1, isGrey], i) => (
            <span
              key={code || i}
              style={{ gridColumn: `span ${width * 4}` }}
              data-code={code || undefined}
              data-grey={isGrey}
              data-down={!!code && down.has(code)}
            />
          ))}
        </div>
      ))}
    </div>
  )
}

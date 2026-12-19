import {
  act,
  fireEvent,
  render,
  screen,
} from '@testing-library/react'
import {
  afterEach,
  describe,
  expect,
  it,
  vi,
} from 'vitest'

import { KeyDisplay } from '@/components/assistant/key-display'
import { keyLifetime, listenForKeys } from '@/components/assistant/key-input'

const rect = { left: 0, top: 100, width: 212, height: 112 }

describe('Mini key display', () => {
  afterEach(() => {
    vi.useRealTimers()
  })

  it('uses 60 blank US keycaps and highlights the HHKB arrow layer', () => {
    vi.useFakeTimers()
    const { container } = render(<KeyDisplay mode="hhkb" rect={rect} above={false} />)
    const down = () => Array.from(container.querySelectorAll<HTMLElement>('[data-down=true]'), k => k.dataset.code)
    for (const [arrow, code] of [['Up', 'BracketLeft'], ['Left', 'Semicolon'], ['Down', 'Slash'], ['Right', 'Quote']]) {
      fireEvent.keyDown(document.body, { key: `Arrow${arrow}`, code: `Arrow${arrow}` })
      expect(down()).toEqual([code, 'Fn'])
    }
    const rows = Array.from(container.querySelectorAll('.assistant-hhkb-row'), row => row.querySelectorAll('[data-code]'))
    expect(rows.map(row => row.length)).toEqual([15, 14, 13, 13, 5])
    expect(rows[2]![0]).toHaveAttribute('data-code', 'ControlLeft')
    expect(rows[1]![13]).toHaveAttribute('data-code', 'Backspace')
    fireEvent.keyDown(document.body, { key: 'p', code: 'KeyP', shiftKey: true, metaKey: true })
    expect(down()).toEqual(['KeyP', 'ShiftLeft', 'MetaLeft'])
    expect(container.querySelector('.assistant-hhkb')?.textContent).toBe('')
    expect(container.querySelector('.assistant-keys-caption')).toHaveTextContent('⇧ ⌘ P')
    act(() => vi.advanceTimersByTime(200))
    expect(down()).toEqual([])
    act(() => vi.advanceTimersByTime(keyLifetime))
    expect(container).toBeEmptyDOMElement()
  })

  it('limits the keycap row and drops the display on window blur', () => {
    const { container } = render(<KeyDisplay mode="keycaps" rect={rect} above={false} />)
    for (const key of 'abcdef') {
      fireEvent.keyDown(document.body, { key })
    }
    expect(container.textContent).toBe('BCDEF')
    fireEvent.blur(document.defaultView!)
    expect(container).toBeEmptyDOMElement()
  })

  it('shows committed input once without mirroring pre-existing or pasted text', () => {
    render(<><input defaultValue="existing" /><KeyDisplay mode="caption" rect={rect} above={false} /></>)
    const field = screen.getByRole('textbox')
    fireEvent.keyDown(field, { key: 'a', code: 'KeyA' })
    fireEvent.input(field, { data: 'a', inputType: 'insertText' })
    fireEvent.compositionStart(field)
    fireEvent.input(field, { data: 'ni', inputType: 'insertCompositionText', isComposing: true })
    fireEvent.compositionEnd(field, { data: '你好' })
    fireEvent.input(field, { data: '你好', inputType: 'insertText' })
    fireEvent.input(field, { data: 'clipboard', inputType: 'insertFromPaste' })
    expect(screen.getByText('a你好')).toBeInTheDocument()
    fireEvent.keyDown(field, { key: 'Backspace', code: 'Backspace' })
    expect(screen.getByText('a你')).toBeInTheDocument()
    expect(screen.queryByText(/existing|ni|clipboard/)).toBeNull()
  })

  it('skips private fields and stops observing when disabled', () => {
    const send = vi.fn()
    const stop = listenForKeys(send)
    const { container } = render(
      <>
        <input type="password" />
        <input autoComplete="one-time-code" />
        <input autoComplete="section-red one-time-code" />
        <input autoComplete={'section-blue billing\tCC-number'} />
        <textarea data-private />
      </>,
    )
    for (const field of container.children) {
      fireEvent.keyDown(field, { key: 'a', code: 'KeyA' })
      fireEvent.input(field, { data: 'a', inputType: 'insertText' })
      fireEvent.compositionEnd(field, { data: '你好' })
    }
    stop()
    fireEvent.keyDown(document.body, { key: 'b' })
    expect(send).not.toHaveBeenCalled()
  })
})

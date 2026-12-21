// PORT: Vue's example takes `marked` from npm, which an NSH app cannot
// import. This is a small `marked(markdown)` of the same shape: Markdown in,
// HTML out, for headings, paragraphs, emphasis, inline code, code blocks,
// links, lists and quotes. (NSH's TextView also reads Markdown itself:
// `<TextView :markdown="input" />`.)

const escape = (text) => text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')

function inline(text) {
  return escape(text)
    .replace(/`([^`]+)`/g, '<code>$1</code>')
    .replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>')
    .replace(/\*([^*]+)\*/g, '<em>$1</em>')
    .replace(/_([^_]+)_/g, '<em>$1</em>')
    .replace(/\[([^\]]+)\]\(([^)\s]+)\)/g, '<a href="$2">$1</a>')
}

export function marked(markdown) {
  const lines = markdown.split('\n')
  const out = []
  let paragraph = []
  let list = null
  const flush = () => {
    if (paragraph.length) out.push(`<p>${inline(paragraph.join(' '))}</p>`)
    paragraph = []
    if (list) out.push(`<${list.tag}>${list.items.map((i) => `<li>${inline(i)}</li>`).join('')}</${list.tag}>`)
    list = null
  }
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i]
    let m
    if (line.startsWith('```')) {
      flush()
      const code = []
      while (++i < lines.length && !lines[i].startsWith('```')) code.push(lines[i])
      out.push(`<pre><code>${escape(code.join('\n'))}</code></pre>`)
    } else if ((m = /^(#{1,6})\s+(.*)$/.exec(line))) {
      flush()
      out.push(`<h${m[1].length}>${inline(m[2])}</h${m[1].length}>`)
    } else if ((m = /^>\s?(.*)$/.exec(line))) {
      flush()
      out.push(`<blockquote><p>${inline(m[1])}</p></blockquote>`)
    } else if ((m = /^\s*(?:([-*+])|(\d+)\.)\s+(.*)$/.exec(line))) {
      const tag = m[1] ? 'ul' : 'ol'
      if (paragraph.length || (list && list.tag !== tag)) flush()
      list ??= { tag, items: [] }
      list.items.push(m[3])
    } else if (line.trim() === '') {
      flush()
    } else {
      if (list) flush()
      paragraph.push(line.trim())
    }
  }
  flush()
  return out.join('\n')
}

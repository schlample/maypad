import MarkdownIt from 'markdown-it';
import DOMPurify from 'dompurify';
const parser = new MarkdownIt({ html: false, linkify: true, breaks: false });
export function renderMarkdown(text: string): DocumentFragment {
  // Keep the sanitized DOM instead of serializing/reparsing thousands of nodes.
  const fragment = DOMPurify.sanitize(parser.render(text), { RETURN_DOM_FRAGMENT: true, FORBID_TAGS: ['script', 'iframe', 'object', 'embed', 'form'], FORBID_ATTR: ['style'] });
  for (const item of fragment.querySelectorAll('li')) {
    const first = item.firstChild; if (first?.nodeType !== Node.TEXT_NODE) continue;
    const match = first.textContent?.match(/^\[([ xX])\]\s/); if (!match) continue;
    const check = document.createElement('input'); check.type = 'checkbox'; check.disabled = true; check.checked = match[1].toLowerCase() === 'x';
    first.textContent = first.textContent!.slice(match[0].length); item.insertBefore(check, first);
  }
  for (const img of fragment.querySelectorAll('img')) {
    const src = img.getAttribute('src') ?? '';
    if (/^https?:\/\//i.test(src)) { img.removeAttribute('src'); img.dataset.remoteSrc = src; img.alt = `[点击加载远程图片：${img.alt || src}]`; img.title = '点击后联网加载图片'; img.style.cursor = 'pointer'; }
    else if (!src.startsWith('data:image/')) { img.removeAttribute('src'); img.dataset.localSrc = src; img.alt = `[本地图片：${img.alt || src}]`; }
  }
  for (const link of fragment.querySelectorAll('a')) { link.setAttribute('rel', 'noopener noreferrer'); link.setAttribute('target', '_blank'); }
  return fragment;
}

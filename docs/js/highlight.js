// Simple Miloo syntax highlighter
(function() {
  const keywords = new Set([
    'fn','if','else','while','break','continue','return','import','null','true','false'
  ]);
  const builtins = new Set([
    'print','push','pop','len','get','set','keys'
  ]);

  function tokenize(src) {
    const tokens = [];
    let i = 0;
    while (i < src.length) {
      const c = src[i];
      // whitespace
      if (/\s/.test(c)) {
        let j = i;
        while (j < src.length && /\s/.test(src[j])) j++;
        tokens.push({type:'ws', text:src.slice(i,j)});
        i = j; continue;
      }
      // line comment
      if (c === '/' && src[i+1] === '/') {
        let j = i;
        while (j < src.length && src[j] !== '\n') j++;
        tokens.push({type:'comment', text:src.slice(i,j)});
        i = j; continue;
      }
      // string
      if (c === '"') {
        let j = i+1;
        while (j < src.length && src[j] !== '"') {
          if (src[j] === '\\') j++;
          j++;
        }
        if (j < src.length) j++;
        tokens.push({type:'string', text:src.slice(i,j)});
        i = j; continue;
      }
      // number
      if (/\d/.test(c) || (c === '.' && /\d/.test(src[i+1]))) {
        let j = i;
        while (j < src.length && /[\d._]/.test(src[j])) j++;
        if (src[j] === '.') {
          j++;
          while (j < src.length && /\d/.test(src[j])) j++;
        }
        tokens.push({type:'number', text:src.slice(i,j)});
        i = j; continue;
      }
      // identifier / keyword
      if (/[A-Za-z_]/.test(c)) {
        let j = i;
        while (j < src.length && /[A-Za-z0-9_]/.test(src[j])) j++;
        const word = src.slice(i,j);
        let type = 'variable';
        if (keywords.has(word)) type = 'keyword';
        else if (builtins.has(word)) type = 'built_in';
        tokens.push({type, text:word});
        i = j; continue;
      }
      // operators / punctuation
      if (/[+\-*/%=<>!&|]/.test(c)) {
        let j = i;
        while (j < src.length && /[+\-*/%=<>!&|]/.test(src[j])) j++;
        tokens.push({type:'operator', text:src.slice(i,j)});
        i = j; continue;
      }
      // single char punctuation
      tokens.push({type:'punctuation', text:c});
      i++;
    }
    return tokens;
  }

  function escapeHtml(t) {
    return t.replace(/&/g,'&amp;').replace(/</g,'&lt;').replace(/>/g,'&gt;');
  }

  function highlightBlock(pre) {
    const code = pre.querySelector('code');
    if (!code) return;
    const lang = (code.className.match(/language-(\w+)/) || [])[1];
    if (lang && lang !== 'miloo') return; // only miloo for now
    const src = code.textContent;
    const tokens = tokenize(src);
    let html = '';
    for (const t of tokens) {
      const esc = escapeHtml(t.text);
      if (t.type === 'ws') html += esc;
      else if (t.type === 'comment') html += `<span class="hljs-comment">${esc}</span>`;
      else html += `<span class="hljs-${t.type}">${esc}</span>`;
    }
    code.innerHTML = html;
  }

  document.addEventListener('DOMContentLoaded', () => {
    document.querySelectorAll('pre').forEach(highlightBlock);

    // Mobile menu
    const toggle = document.querySelector('.menu-toggle');
    const sidebar = document.querySelector('.sidebar');
    const overlay = document.querySelector('.overlay');
    if (toggle && sidebar) {
      toggle.addEventListener('click', () => {
        sidebar.classList.toggle('open');
        if (overlay) overlay.classList.toggle('open');
      });
      if (overlay) {
        overlay.addEventListener('click', () => {
          sidebar.classList.remove('open');
          overlay.classList.remove('open');
        });
      }
    }
  });
})();

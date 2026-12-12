// Code shown from the middle of a function keeps the function's indentation: this removes the
// indentation every line of a block shares, so the block starts at its left edge and the copy
// button copies it that way. It runs after highlighting, so it edits text nodes in place.
(function () {
  "use strict";

  function sharedIndent(text) {
    let shared = Infinity;
    for (const line of text.split("\n")) {
      if (line.trim() === "") continue;
      const indent = line.length - line.trimStart().length;
      if (indent < shared) shared = indent;
    }
    return shared === Infinity ? 0 : shared;
  }

  function dedent(code) {
    const indent = sharedIndent(code.textContent);
    if (indent === 0) return;
    const walker = document.createTreeWalker(code, NodeFilter.SHOW_TEXT);
    // How many spaces are still to remove at the start of the current line.
    let toRemove = indent;
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      let out = "";
      for (const char of node.nodeValue) {
        if (char === "\n") {
          toRemove = indent;
          out += char;
        } else if (toRemove > 0 && char === " ") {
          toRemove -= 1;
        } else {
          toRemove = 0;
          out += char;
        }
      }
      node.nodeValue = out;
    }
  }

  document.querySelectorAll("main pre > code").forEach(dedent);
})();

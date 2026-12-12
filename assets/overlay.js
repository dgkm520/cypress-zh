/*
 * cypress-zh 注入脚本：在 DOM 层把 Cypress 界面上的英文换成中文。
 * 只做文本与少量属性的替换，不碰任何业务逻辑；删掉这段即可完全恢复英文。
 * 由 cypress-zh 程序填入词表后，注入到页面正文结束标签之前。
 */
(function () {
  if (window.__CYPRESS_ZH__) return;
  window.__CYPRESS_ZH__ = 1;

  var EXACT = __EXACT__;

  /* 整串匹配的规则（带变量的句子） */
  var RULES = [
    [/^Start (E2E|Component) Testing in (.+)$/, function (m) {
      return m[1] === "E2E" ? "在 " + m[2] + " 中启动端到端测试" : "在 " + m[2] + " 中启动组件测试";
    }],
    [/^Opening (E2E|Component) Testing in (.+)$/, function (m) {
      return "正在 " + m[2] + " 中打开" + (m[1] === "E2E" ? "端到端" : "组件") + "测试……";
    }],
    [/^Running (.+)$/, function (m) { return "正在 " + m[1] + " 中运行"; }],
    [/^Upgrade to Cypress (.+)$/, function (m) { return "升级到 Cypress " + m[1]; }]
  ];

  /* 短语兜底：只用于长句里夹着的固定说法 */
  var PHRASES = [
    ["E2E Testing", "端到端测试"],
    ["Component Testing", "组件测试"]
  ];

  var SKIP = { SCRIPT: 1, STYLE: 1, CODE: 1, PRE: 1, TEXTAREA: 1 };
  var ATTRS = ["title", "placeholder", "aria-label", "alt"];
  var writing = false;
  var dict = Object.create(null);

  for (var i = 0; i < EXACT.length; i++) dict[EXACT[i][0]] = EXACT[i][1];

  function translate(raw) {
    var t = raw.trim();
    if (!t) return null;
    if (t in dict) return raw.replace(t, dict[t]);
    for (var r = 0; r < RULES.length; r++) {
      var m = t.match(RULES[r][0]);
      if (m) return raw.replace(t, RULES[r][1](m));
    }
    var out = raw, hit = false;
    for (var p = 0; p < PHRASES.length; p++) {
      if (out.indexOf(PHRASES[p][0]) > -1) {
        out = out.split(PHRASES[p][0]).join(PHRASES[p][1]);
        hit = true;
      }
    }
    return hit ? out : null;
  }

  function doText(node) {
    var p = node.parentNode;
    if (!p || SKIP[p.nodeName]) return;
    var v = translate(node.nodeValue);
    if (v !== null && v !== node.nodeValue) {
      writing = true;
      node.nodeValue = v;
      writing = false;
    }
  }

  function doAttrs(el) {
    if (!el.getAttribute || SKIP[el.nodeName]) return;
    for (var i = 0; i < ATTRS.length; i++) {
      var a = ATTRS[i], v = el.getAttribute(a);
      if (!v) continue;
      var nv = translate(v);
      if (nv !== null && nv !== v) {
        writing = true;
        el.setAttribute(a, nv);
        writing = false;
      }
    }
  }

  function walk(root) {
    if (!root || !root.nodeType) return;
    if (root.nodeType === 3) { doText(root); return; }
    if (root.nodeType !== 1) return;
    if (SKIP[root.nodeName]) return;
    doAttrs(root);
    var kids = root.childNodes;
    for (var i = 0; i < kids.length; i++) walk(kids[i]);
  }

  var queue = [], scheduled = false;
  function flush() {
    scheduled = false;
    var items = queue;
    queue = [];
    for (var i = 0; i < items.length; i++) walk(items[i]);
  }
  function enqueue(n) {
    if (writing) return;
    queue.push(n);
    if (!scheduled) { scheduled = true; setTimeout(flush, 0); }
  }

  var mo = new MutationObserver(function (muts) {
    for (var i = 0; i < muts.length; i++) {
      var m = muts[i];
      if (m.type === "characterData") enqueue(m.target);
      else if (m.type === "attributes") enqueue(m.target);
      else for (var j = 0; j < m.addedNodes.length; j++) enqueue(m.addedNodes[j]);
    }
  });

  /* 同源 iframe 也顺带处理（跨域的直接跳过） */
  function hookFrames() {
    var frames = document.querySelectorAll("iframe");
    for (var i = 0; i < frames.length; i++) {
      try {
        var d = frames[i].contentDocument;
        if (!d || !d.body || d.__CYPRESS_ZH__) continue;
        d.__CYPRESS_ZH__ = 1;
        d.documentElement.lang = "zh-CN";
        walk(d.body);
        new MutationObserver(function (muts) {
          for (var k = 0; k < muts.length; k++) {
            var m = muts[k];
            if (m.type === "characterData") enqueue(m.target);
            else if (m.type === "attributes") enqueue(m.target);
            else for (var j = 0; j < m.addedNodes.length; j++) enqueue(m.addedNodes[j]);
          }
        }).observe(d.documentElement, {
          childList: true, subtree: true, characterData: true,
          attributes: true, attributeFilter: ATTRS
        });
      } catch (e) { /* 跨域，忽略 */ }
    }
  }

  function start() {
    try { document.documentElement.lang = "zh-CN"; } catch (e) {}
    walk(document.body);
    mo.observe(document.documentElement, {
      childList: true, subtree: true, characterData: true,
      attributes: true, attributeFilter: ATTRS
    });
    hookFrames();
    setInterval(hookFrames, 1500);
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", start);
  } else {
    start();
  }
})();

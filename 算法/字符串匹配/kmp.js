/*
 * 以文本串 s = "ababababacababac"、模式串 p = "ababac" 为例。
 * 最初匹配了 "ababa"，随后 s[5] 的 'b' 与 p[5] 的 'c' 失配。
 * 将模式串右移一位，保留 4 个字符的重叠，但 "abab" 与 "baba" 不相等。
 * 将模式串右移两位，重叠部分是 "aba"，恰好是 "ababa" 的最长相等真前后缀。
 * 因此 j 从 5 回退到 3，继续用同一个 s[5] 与 p[3] 比较。
 *
 * nex[i] 保存 p[0..i] 的最长相等真前后缀长度。
 * "ababac" 的 nex 为 [0, 0, 1, 2, 3, 0]。构造 nex 时也用已求出的值回退。
 * 两轮扫描中，每个字符最多让 j 增加 1，每次回退都让 j 减少，
 * 因此总时间复杂度为 O(n + m)。
 */

function kmp(s, p) {
    const n = p.length;
    const m = s.length;
    if (n === 0) return [];

    const nex = Array(n).fill(0);
    let j = 0;

    // 单个字符的最长相等真前后缀长度为 0，从第二个字符开始计算。
    for (let i = 1; i < n; i++) {
        while (j > 0 && p[i] !== p[j]) {
            j = nex[j - 1];
        }
        if (p[i] === p[j]) {
            j++;
        }
        nex[i] = j;
    }

    const matches = [];
    j = 0;

    for (let i = 0; i < m; i++) {
        while (j > 0 && s[i] !== p[j]) {
            j = nex[j - 1];
        }
        if (s[i] === p[j]) {
            j++;
        }
        if (j === n) {
            matches.push(i - n + 1);
            // 保留能参与下一次匹配的后缀，以便找到重叠匹配。
            j = nex[j - 1];
        }
    }

    return matches;
}

if (require.main === module) {
    const fs = require("node:fs");
    // 输入依次为 n、p、m、s，长度由读入的字符串取得。
    const [, p, , s] = fs.readFileSync(0, "utf8").split(/\r?\n/);
    if (p !== undefined && s !== undefined) {
        console.log(kmp(s, p).join(" "));
    }
}

import sys

read = sys.stdin.buffer.readline
n, m = map(int, read().split())
s = read().strip()

P = 131
MASK = (1 << 64) - 1
a = [0] * (n + 1)
b = [1] * (n + 1)

# a[i] 保存前 i 个字符的哈希，第 i 个字符的权重为 P^(i-1)。
# b[i] 保存 P^i。两张表的计算都只保留低 64 位。
for i, code in enumerate(s, 1):
    a[i] = (a[i - 1] + code * b[i - 1]) & MASK
    b[i] = (b[i - 1] * P) & MASK


def query(left, right):
    # 前缀相减后，将子串首字符的权重从 P^(left-1) 对齐到 P^(n-1)。
    return ((a[right] - a[left - 1]) * b[n - left]) & MASK


answers = []
for _ in range(m):
    l1, r1, l2, r2 = map(int, read().split())
    same = r1 - l1 == r2 - l2 and query(l1, r1) == query(l2, r2)
    answers.append("Yes" if same else "No")

sys.stdout.write("\n".join(answers) + "\n" if answers else "")

n=int(input())
p=input()
m=int(input())
s=input()

nex=[0]*(n+1)
j=0
""" 
比如   
ababababacababac
     |
ababac  
ababac 中最后的c失配后，传统做法时将模式串右移1位、2位、3位...进行尝试匹配

考虑已匹配部分 ababa, 这3个操作其实是在验证对应的问题

右移一位，就是想问 前4位和后4位相同吗？ 也就是最长前后缀是不是4？
右移二位，就是想问 前3位和后3位相同吗？ 也就是最长前后缀是不是3？
右移三位，就是想问 前2位和后2位相同吗？ 也就是最长前后缀是不是2？
..
一共m次操作

而且，可以发现每次匹配一个母串s的位置后，都会寻找一次，也就是执行上述的n次操作

如果能够将上面的信息预处理出来，将会加速匹配过程，而且这个信息只需要考虑模式串p，也就是ababac

ababac
 ababac     计算前两位的LPS
 
ababac
  ababac    计算前3、4、5位的LPS
 
ababac
     ababac    计算前6位的LPS    

匹配的过程中又可以用到生成的LPS数组
 
"""
# 计算模式串p中 0～i 字符的 Longest Prefix Suffix 最长前后缀
# 一个字符的LPS默认为0，所以从第二个字符开始
for i in range(1,n):
    while j and p[i]!=p[j]: j=nex[j-1]
    if p[i]==p[j]: j+=1
    # 记录结果
    nex[i]=j  

j=0
# 从母串的第1个字符开始匹配
for i in range(m):
    while j and s[i] != p[j]: j=nex[j-1]
    if s[i]==p[j]: j+=1
    # 匹配到模式串尾部，表示已经匹配上，输入答案，j回到上个 最长前后缀位置 保留之前匹配的结果
    
    if j==n:
        j=nex[j-1]
        print(i-n+1,end=" ")

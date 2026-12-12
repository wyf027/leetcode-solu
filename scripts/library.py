"""Build searchable and Markdown indexes from the library. Python 3.10+, stdlib."""
import argparse
import hashlib
import json
import os
import re
from collections import defaultdict, Counter
from pathlib import Path
from urllib.parse import quote, unquote

ROOT = Path(__file__).resolve().parents[1]
os.chdir(ROOT)
HUB = 'https://github.com/wyf027/'
SITE = 'https://wyf027.github.io/leetcode-solu/'
SOURCES = ['problems', 'topics', 'contests', 'templates', 'courses', 'review']
PLATFORMS = dict(leetcode='LeetCode', acwing='AcWing', nowcoder='牛客',
                 atcoder='AtCoder', huawei='华为机试', luogu='洛谷')
LABELS = dict(topics='专题', contests='竞赛', templates='模板', courses='课程', review='复习')
CODE = re.compile(r'(?:\d{4,}|lc[prs]-\d+|interview-\d+-\d+)')

def load(key):
    return json.loads(Path('catalog', key+'.json').read_text(encoding='utf-8'))

def write(path, data):
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(data.rstrip()+'\n', encoding='utf-8')

def link(title, path):
    return '['+title.replace('|','／').replace('[','【').replace(']','】')+']('+quote(path,safe='/:#-._')+')'

def sources():
    return sorted(p for d in SOURCES for p in Path(d).rglob('*') if p.is_file()
                  and not p.name.startswith('.') and '__pycache__' not in p.parts)

def build():
    pages, videos, projects = map(load, ['pages','videos','projects'])
    old = {v:k for k,v in load('paths').items()}
    assert len(old)==len(load('paths')), '两条旧路径指向同一文件'
    assert all(Path(p).is_file() for p in old), '旧路径映射已失效，请更新 catalog/paths.json'
    assert all(re.fullmatch(r'[a-z0-9-]+',s) for s in projects)
    rows = {}
    def get(platform, code, title):
        return rows.setdefault((platform,code),dict(platform=platform,code=code,
            title=title,tags=[],notes=[],videos=[],demo=''))
    for code,(title,stem) in pages.items():
        assert CODE.fullmatch(code) and stem.startswith(code+'-') and '/' not in stem
        get('LeetCode',code,title)['demo']=stem
    for code,paths in videos.items():
        assert all(re.fullmatch(r'(output|leetcode-videos)/[a-zA-Z0-9_./-]+\.mp4',p)
                   and '..' not in p and int(re.search(r'\d+',Path(p).name)[0])==int(code) for p in paths)
        get('LeetCode',code,code)['videos']=paths
    hashes=defaultdict(list)
    for f in sources():
        p=str(f)
        parts=f.parts
        assert f.stat().st_size < 5*1024**2, p
        dig=hashlib.sha256(f.read_bytes()).hexdigest()
        hashes[dig].append(p)
        src=old.get(p,p)
        if parts[:2]==('problems','leetcode') and CODE.fullmatch(parts[2]):
            code=parts[2]
            title={'3070':'元素和小于等于 k 的子矩阵的数目'}.get(code,'第 '+code+' 题')
            row=get('LeetCode',code,title)
            tag=f.stem
            if tag.startswith('daily-'): tag='日常练习'
            elif tag.startswith('课程-'): tag=tag[3:]
            if tag in ['solution','README','notes']: tag='题解'
        else:
            platform=PLATFORMS[parts[1]] if parts[0]=='problems' else LABELS[parts[0]]
            tag=parts[-2]
            code=p
            row=get(platform,code,f.stem if f.stem!='README' else tag)
        if tag not in row['tags']: row['tags'].append(tag)
        row['notes'].append([tag,p,src,f.stat().st_size==0])
    items=list(rows.values())
    for name,repo in projects.items():
        items.append(dict(platform='项目',code=name,title=name,tags=[repo],notes=[],demo='',videos=[],repo=repo))
    items.sort(key=lambda r:(r['platform']!='LeetCode',r['platform'],r['code']))
    write('docs/data.js','window.LIBRARY='+json.dumps(items,ensure_ascii=False,separators=(',',':'))+';')
    counts=Counter(r['platform'] for r in items)
    count=sum(len(r['notes']) for r in items)
    multi=sum(sum(not n[3] for n in r['notes'])>1 for r in items)
    md=['# 题目与笔记索引','',f'[搜索与筛选]({SITE}) · [仓库首页](README.md) · [历史路径对照](catalog/paths.json)','']
    grouped=defaultdict(list)
    for r in items:
        if r['notes']:grouped[r['platform']].append(r)
    for key,group in grouped.items():
        md+=['## '+key,'','| 题目或资料 | 解法与来源 |','| --- | --- |']
        for r in group:
            title=(r['code']+' ' if key=='LeetCode' and CODE.fullmatch(r['code']) else '')+r['title']
            links=' · '.join(link(('待补' if empty else tag)+' '+Path(p).suffix[1:],p) for tag,p,_,empty in r['notes'])
            md.append('| '+title.replace('|','／')+' | '+links+' |')
        md+=['']
    write('INDEX.md','\n'.join(md))
    tags=defaultdict(list)
    for r in items:
        for tag,p,src,empty in r['notes']:
            if r['platform']=='LeetCode':
                tags['待补' if empty else tag].append(link(r['code']+' '+r['title'],p))
    columns=['# 复习清单','','[返回首页](README.md) · [所有笔记](INDEX.md)','']
    for tag in sorted(tags,key=lambda s:(s!='错题',s)):
        columns+=['## '+tag,'']+['- '+line for line in tags[tag]]+['']
    write('TOPICS.md','\n'.join(columns))
    readme=['# 算法知识库','',f'**[打开检索页]({SITE})**　[按平台查题](INDEX.md)　[按专题复习](TOPICS.md)　[错题](TOPICS.md#错题)','',
        f'{count:,} 份学习文件 · {len(pages):,} 个交互页 · {sum(map(len,videos.values())):,} 个视频 · {len(projects)} 个项目','',
        '输入题号、中文题名或原路径，即可找到相关笔记、演示源码和不同版本的视频。离线检索可直接打开 `docs/index.html`。','',
        '## 常用入口','',
        ' · '.join(link(name,'problems/'+k+'/') for k,name in PLATFORMS.items() if Path('problems',k).is_dir()),'',
        ' · '.join(link(name,k+'/') for k,name in LABELS.items()),'',
        '## 同题多解','',f'有 {multi} 道题保留了多份笔记。','']
    for code in ['0042','0300','0084']:
        r=rows['LeetCode',code]
        readme.append('- '+code+' '+r['title']+'　'+' · '.join(link(tag,p) for tag,p,_,empty in r['notes'])+f' · [全部资源]({SITE}?q={code})')
    readme+=['','## 相关仓库','']
    for repo,name in [('algorithm-visualization','交互演示与视频脚本'),('personal-lab','工程、工具与游戏'),('illustrated-library','古籍与科幻图册'),('daily-research','研究报告'),('agent-config','Agent 配置（私有）')]:
        readme.append('- '+link(name,HUB+repo))
    readme+=['- '+link('视频归档',HUB+'leetcode-solu/tree/media'),'','[迁移记录与维护方法](MAINTENANCE.md) · [历史目录](catalog/paths.json) · [本机工作台演示](https://local-workbench-codex.vercel.app/)']
    write('README.md','\n'.join(readme))
    print(count,'files,',len(pages),'demos,',multi,'multi-note problems,',sum(len(x)>1 for x in hashes.values()),'duplicate content groups')
    return items,hashes

def check():
    for md in ['README.md','TOPICS.md','INDEX.md','MAINTENANCE.md']:
        for target in re.findall(r'\]\(([^)]+)\)',Path(md).read_text()):
            if not target.startswith(('https://','#')):
                assert Path(unquote(target.split('#')[0])).exists(),target
    import subprocess
    paths=subprocess.check_output(['git','ls-files','-z']).decode().strip('\0').split('\0')
    for p in filter(None,paths):
        f=Path(p)
        if not f.is_file():continue
        assert f.stat().st_size<5*1024**2 and f.suffix not in {'.mp4','.pem','.key'},p
        assert f.name!='.env' and not f.name.startswith('.env.'), p
        assert not re.search(rb'gh[pousr]_[a-zA-Z0-9]{34,}|sk-[a-zA-Z0-9_-]{35,}|-----BEGIN (?:RSA |EC |OPENSSH )?PRIVATE KEY-----',f.read_bytes()),p
    print('Local links, file sizes and common credential patterns checked.')

if __name__=='__main__':
    cli=argparse.ArgumentParser()
    cli.add_argument('command',choices=['build','check','new','duplicates'],default='build',nargs='?')
    cli.add_argument('number',nargs='?',type=int)
    args=cli.parse_args()
    if args.command=='new':
        if not args.number or args.number<1:cli.error('请提供正整数题号')
        code=f'{args.number:04d}'
        p=Path('problems/leetcode',code,'notes.md')
        p.parent.mkdir(parents=True,exist_ok=True)
        with p.open('x',encoding='utf8') as h:
            h.write('# '+code+' '+load('pages').get(code,[''])[0]+'\n\n## 思路\n\n## 实现\n\n## 复杂度\n\n## 易错点\n')
    items,hashes=build()
    if args.command=='check':check()
    if args.command=='duplicates':
        for paths in hashes.values():
            if len(paths)>1:print(*paths,sep=' ⇄ ')

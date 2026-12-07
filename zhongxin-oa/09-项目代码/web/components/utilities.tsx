'use client';

import { useEffect, useRef, useState, type ReactNode } from 'react';
import { Alert, Avatar, Button, Card, List, Modal, Popconfirm, Segmented, Space, Table, Tag } from 'antd';
import { AudioOutlined, BankOutlined, BookOutlined, CalendarOutlined, ContactsOutlined, FileTextOutlined, FolderOutlined, PlusOutlined, RightOutlined, RocketOutlined, TeamOutlined, UploadOutlined } from '@ant-design/icons';
import { api, errorMessage, useList } from '../lib/api';
import { newId, type Contact, type Knowledge, type Member, type Project, type Report, type Schedule } from '../lib/model';
import { ActionLink, Back, byName, DataState, FormModal, Heading, Search, searchMatch, SelectField, Status, TextField, useAction, type Scope } from './common';

type Utility = { name: string; href: string; icon: ReactNode; detail: string; group: string };

function abilities(scope: Scope) {
  const has = (...values: string[]) => values.some(value => scope.permissions.includes(value));
  return { finance: scope.session.user.role === 'hq_admin' || has('enterprise', 'projects'),
    knowledge: has('knowledge_read', 'knowledge_write'), report: has('disclosure_read', 'disclosure_write', 'audit_read') };
}

function tools(scope: Scope): Utility[] {
  const permission = abilities(scope);
  return [
    { name: '项目管理', href: 'projects', icon: <FolderOutlined />, detail: '客户、合同与审批', group: '项目' },
    { name: '客户管理', href: 'customers', icon: <TeamOutlined />, detail: '客户关系与跟进', group: '日常协作' },
    { name: '合同管理', href: 'contracts', icon: <FileTextOutlined />, detail: '合同审批、风险、合同进度追踪', group: '项目' },
    { name: '通讯录', href: 'contacts', icon: <ContactsOutlined />, detail: '客户成员与联系人', group: '日常协作' },
    { name: '日程', href: 'schedule', icon: <CalendarOutlined />, detail: '安排与到时提醒', group: '日常协作' },
    { name: '录音纪要', href: 'recordings', icon: <AudioOutlined />, detail: '浏览器录音与会议纪要', group: '日常协作' },
    ...(permission.knowledge ? [{ name: '知识库', href: 'knowledge', icon: <BookOutlined />, detail: '知识资料与草稿', group: '日常协作' }] : []),
    { name: '技能库', href: 'skills', icon: <RocketOutlined />, detail: '查看导入的技能说明', group: '日常协作' },
    ...(permission.finance ? [{ name: '财务资金', href: 'finance', icon: <BankOutlined />, detail: '应收、回款、付款确认与发票', group: '财务与报告' }] : []),
    ...(permission.report ? [{ name: '报告中心', href: 'reports', icon: <FileTextOutlined />, detail: '总结报告与披露报告', group: '财务与报告' }] : [])
  ];
}

export function Workspace({ scope }: { scope: Scope }) {
  const [query, setQuery] = useState('');
  const projects = useList<Project>(scope.path('/projects'));
  const menu = tools(scope);
  const results = [
    ...projects.items.filter(project => searchMatch(query, project.id, project.number, project.name)).map(project => ({
      name: project.name, href: 'projects/' + encodeURIComponent(project.id), icon: <FolderOutlined />, detail: '项目 · ' + project.stage, group: '项目'
    })),
    ...menu.filter(item => searchMatch(query, item.name, item.detail))
  ];
  return <div className="stack workspace">
    <h1 className="sr-only">工作台</h1>
    <div className="workspace-search"><Search value={query} onChange={setQuery} placeholder="搜索项目或应用" /></div>
    {query.trim() ? <DataState loading={projects.loading} error={projects.error} empty={!results.length ? '没有匹配的项目或应用' : undefined}>
      <Card><p className="muted search-total">找到 {results.length} 个入口</p>
        <List dataSource={results} renderItem={item => <List.Item><a className="workspace-result" href={'#' + item.href}>
          <span className="feature-icon">{item.icon}</span><span><strong>{item.name}</strong><small>{item.detail}</small></span><RightOutlined />
        </a></List.Item>} />
      </Card>
    </DataState> : <>
      <a className="workspace-hero" href="#projects">
        <div><h2>项目管理</h2><RightOutlined /></div>
        {projects.error ? <small>{projects.error}</small> : !projects.loading && <p><span><strong>{projects.items.filter(item => !item.closed).length}</strong> 进行中</span><small>共 {projects.items.length} 个项目</small></p>}
      </a>
      {['日常协作', '财务与报告'].map(group => {
        const items = menu.filter(item => item.group === group);
        return items.length > 0 && <section className="workspace-group" key={group}><h2>{group}</h2>
          <div className="tool-grid">{items.map(item => <a className="tool-card" key={item.href} href={'#' + item.href}>{item.icon}<strong>{item.name}</strong></a>)}</div>
        </section>;
      })}
    </>}
  </div>;
}

export function Utilities({ scope, section }: { scope: Scope; section: string }) {
  const access = abilities(scope);
  if (section === 'schedule') return <Schedules scope={scope} />;
  if (section === 'contacts') return <Contacts scope={scope} />;
  if (section === 'knowledge' && access.knowledge) return <Documents key="knowledge" scope={scope} />;
  if (section === 'reports' && access.report) return <Documents key="reports" scope={scope} reports />;
  if (section === 'recordings') return <Recordings key={scope.session.user.id} scope={scope} />;
  if (section === 'skills') return <Skills key={scope.session.user.id} scope={scope} />;
  return <Alert showIcon type="warning" message="当前身份无权访问此页面" action={<Button href="#workspace">返回工作台</Button>} />;
}

function Schedules({ scope }: { scope: Scope }) {
  const schedules = useList<Schedule>(scope.path('/schedules'));
  const projects = useList<Project>(scope.path('/projects'));
  const [editing, setEditing] = useState<Schedule | 'new'>();
  return <div className="stack">
    <Back to="workspace">返回工作台</Back>
    <Heading title="日程" action={<Button type="primary" icon={<PlusOutlined />} onClick={() => setEditing('new')}>新建日程</Button>} />
    <Card><DataState loading={schedules.loading} error={schedules.error}>
      <Table rowKey="id" scroll={{ x: 620 }} dataSource={schedules.items} locale={{ emptyText: '暂无日程' }} columns={[
        { title: '事项', render: (_, item) => <Button type="link" className="plain-link" onClick={() => setEditing(item)}>{item.title}</Button> },
        { title: '日期和时间', render: (_, item) => item.date + ' ' + item.time },
        { title: '时区', dataIndex: 'timezone' }, { title: '关联项目', render: (_, item) => {
          const project = projects.items.find(project => project.id === item.projectId);
          return project ? <ActionLink to={'projects/' + encodeURIComponent(project.id)}>{project.name}</ActionLink> : '—';
        } }, { title: '备注', dataIndex: 'note', render: value => value || '—' }
      ]} />
    </DataState></Card>
    {editing && <ScheduleEditor scope={scope} schedule={editing === 'new' ? undefined : editing} close={() => setEditing(undefined)} saved={schedules.refresh} />}
  </div>;
}

function ScheduleEditor({ scope, schedule, close, saved }: {
  scope: Scope; schedule?: Schedule; close: () => void; saved: () => void;
}) {
  const projects = useList<Project>(scope.path('/projects'));
  const zones = Array.from(new Set(['Asia/Shanghai', Intl.DateTimeFormat().resolvedOptions().timeZone, 'UTC', 'Asia/Hong_Kong', 'Asia/Singapore', 'Asia/Tokyo', 'Europe/London', 'America/New_York']));
  return <FormModal title={schedule ? '编辑日程' : '新建日程'} close={close} initial={schedule ?? { timezone: 'Asia/Shanghai' }} submit={async values => {
    await api(scope.path('/schedules' + (schedule ? '/' + encodeURIComponent(schedule.id) : '')), schedule ? 'PUT' : 'POST', values); saved();
  }}>
    <TextField name="title" label="事项" required />
    <div className="form-grid"><TextField name="date" label="日期" type="date" required /><TextField name="time" label="时间" type="time" required /></div>
    <SelectField name="timezone" label="时区" options={zones.map(value => ({ value, label: value }))} required />
    <SelectField name="projectId" label="关联项目" options={byName(projects.items.filter(project => !project.closed))} />
    <TextField name="note" label="备注" multiline />
  </FormModal>;
}

function Contacts({ scope }: { scope: Scope }) {
  const members = useList<Member>(scope.path('/members'));
  const contacts = useList<Contact>(scope.path('/contacts'));
  const [tab, setTab] = useState('客户成员');
  const [editing, setEditing] = useState<Contact | 'new'>();
  const [query, setQuery] = useState('');
  const current = editing === 'new' ? undefined : editing;
  return <div className="stack">
    <Back to="workspace">返回工作台</Back><Heading title="通讯录" action={tab === '我的联系人' && <Button type="primary" icon={<PlusOutlined />} onClick={() => setEditing('new')}>新建联系人</Button>} />
    <Card><div className="filters"><Segmented options={['客户成员', '我的联系人']} value={tab} onChange={setTab} /><Search value={query} onChange={setQuery} placeholder="搜索姓名或用户名" /></div>
      {tab === '客户成员' ? <DataState loading={members.loading} error={members.error}>
        <List dataSource={members.items.filter(member => searchMatch(query, member.name, member.username))} locale={{ emptyText: '暂无成员' }}
          renderItem={item => <List.Item><List.Item.Meta avatar={<Avatar className="avatar">{item.name.slice(-2)}</Avatar>} title={item.name} description={item.username} /></List.Item>} />
      </DataState> : <DataState loading={contacts.loading} error={contacts.error}>
        <List dataSource={contacts.items.filter(contact => searchMatch(query, contact.name, contact.phone))} locale={{ emptyText: '暂无联系人' }}
          renderItem={item => <List.Item actions={[<Button key="edit" type="link" onClick={() => setEditing(item)}>编辑</Button>]}>
            <List.Item.Meta avatar={<Avatar className="avatar">{item.name.slice(-2)}</Avatar>} title={item.name}
              description={<>{item.phone && <a href={'tel:' + item.phone}>{item.phone}</a>}{item.note && <div>{item.note}</div>}</>} />
          </List.Item>} />
      </DataState>}
    </Card>
    {editing && <FormModal title={current ? '编辑联系人' : '新建联系人'} close={() => setEditing(undefined)} initial={current} submit={async values => {
      await api(scope.path('/contacts' + (current ? '/' + encodeURIComponent(current.id) : '')), current ? 'PUT' : 'POST', values); contacts.refresh();
    }}>
      <TextField name="name" label="姓名" required /><TextField name="phone" label="电话号码" type="tel" /><TextField name="note" label="备注" multiline />
    </FormModal>}
  </div>;
}

function Documents({ scope, reports }: { scope: Scope; reports?: boolean }) {
  const title = reports ? '报告中心' : '知识库';
  const path = reports ? '/reports' : '/knowledge';
  const canWrite = scope.permissions.includes(reports ? 'disclosure_write' : 'knowledge_write');
  const records = useList<Report | Knowledge>(scope.path(path));
  const members = useList<Member>(reports && canWrite ? scope.path('/members') : undefined);
  const [view, setView] = useState<Report>();
  const [edit, setEdit] = useState<Report | 'new'>();
  const [query, setQuery] = useState('');
  const action = useAction();
  const editing = edit === 'new' ? undefined : edit;
  return <div className="stack">
    <Back to="workspace">返回工作台</Back>
    <Heading title={title} action={canWrite && <Button type="primary" icon={<PlusOutlined />} onClick={() => setEdit('new')}>{reports ? '新建报告' : '新增知识'}</Button>} />
    <Card><div className="filters"><Search value={query} onChange={setQuery} placeholder={reports ? '搜索报告' : '搜索知识资料'} /></div>
      <DataState loading={records.loading} error={records.error}>
        <List dataSource={records.items.filter(item => searchMatch(query, item.title, item.body))} locale={{ emptyText: reports ? '暂无可见报告' : '暂无可见知识资料' }}
          renderItem={item => <List.Item actions={[<Button key="view" type="link" onClick={() => setView(item)}>查看</Button>,
            ...(canWrite && item.status === 'draft' ? [<Button key="edit" type="link" onClick={() => setEdit(item)}>编辑</Button>] : [])
          ]}><List.Item.Meta title={<>{item.title} <Status value={item.status === 'sent' ? '已发送' : item.status} /></>} description={<span className="truncate">{item.body}</span>} /></List.Item>} />
      </DataState>
    </Card>
    {view && <Modal open title={view.title} width={680} onCancel={() => setView(undefined)} footer={<Button onClick={() => setView(undefined)}>关闭</Button>}>
      <div className="prose">{view.body}</div>
    </Modal>}
    {edit && <FormModal title={editing ? '编辑' + (reports ? '报告' : '知识资料') : '新建' + (reports ? '报告' : '知识资料')} width={650} close={() => setEdit(undefined)} initial={editing}
      submit={async values => {
        await api(scope.path(path + (editing ? '/' + encodeURIComponent(editing.id) : '')), editing ? 'PUT' : 'POST', values); records.refresh();
      }}>
      <TextField name="title" label="标题" required /><TextField name="body" label="内容" multiline required />
      {reports && <SelectField name="recipientId" label="收件人" options={byName(members.items)} />}
      {!reports && editing?.status === 'draft' && <Popconfirm title="发布此资料？" onConfirm={() => action.run(
        () => api(scope.path(path + '/' + encodeURIComponent(editing.id)), 'PUT', { status: 'published' }), () => { records.refresh(); setEdit(undefined); }, '已发布'
      )}><Button>发布已保存的草稿</Button></Popconfirm>}
    </FormModal>}
  </div>;
}

function Recordings({ scope }: { scope: Scope }) {
  const [error, setError] = useState('');
  const [recording, setRecording] = useState(false);
  const [url, setUrl] = useState('');
  const [note, setNote] = useState('');
  const device = useRef<MediaRecorder | null>(null);
  const key = 'oai-recording-note:' + scope.session.user.id;

  useEffect(() => {
    setNote(localStorage.getItem(key) ?? '');
    return () => {
      if (device.current?.state === 'recording') {
        device.current.onstop = null;
        device.current.stop();
      }
      device.current?.stream.getTracks().forEach(track => track.stop());
    };
  }, [key]);
  useEffect(() => () => { if (url) URL.revokeObjectURL(url); }, [url]);

  async function start() {
    setError('');
    let stream: MediaStream | undefined;
    try {
      if (!navigator.mediaDevices?.getUserMedia || typeof MediaRecorder === 'undefined') throw new Error('当前浏览器环境无法使用麦克风，请通过 HTTPS 打开应用。');
      stream = await navigator.mediaDevices.getUserMedia({ audio: true });
      const recorder = new MediaRecorder(stream);
      const parts: Blob[] = [];
      device.current = recorder;
      recorder.ondataavailable = event => parts.push(event.data);
      recorder.onstop = () => {
        recorder.stream.getTracks().forEach(track => track.stop());
        setUrl(URL.createObjectURL(new Blob(parts, { type: recorder.mimeType })));
        setRecording(false);
      };
      recorder.start();
      setRecording(true);
    } catch (failure) { stream?.getTracks().forEach(track => track.stop()); setError(errorMessage(failure)); }
  }

  return <div className="stack">
    <Back to="workspace">返回工作台</Back><Heading title="录音纪要" />
    <Card title="浏览器录音" extra={<Button type="primary" icon={<AudioOutlined />} onClick={() => recording ? device.current?.stop() : void start()}>{recording ? '结束录音' : '开始录音'}</Button>}>
      {error && <Alert type="warning" showIcon message={error} />}
      {url ? <Space wrap><audio controls src={url} /><Button href={url} download="会议录音">下载录音</Button></Space> : <p className="muted">{recording ? '正在录音' : '录音保留在当前页面，可在结束后下载。'}</p>}
    </Card>
    <Card title="会议纪要"><label className="muted" htmlFor="minutes">纪要自动保存在此浏览器。</label>
      <textarea id="minutes" className="native-textarea" value={note} onChange={event => { setNote(event.target.value); localStorage.setItem(key, event.target.value); }} rows={6} />
    </Card>
  </div>;
}

type Skill = { id: string; name: string; content: string };
function Skills({ scope }: { scope: Scope }) {
  const [skills, setSkills] = useState<Skill[]>([]);
  const [view, setView] = useState<Skill>();
  const [error, setError] = useState('');
  const key = 'oai-skills:' + scope.session.user.id;
  useEffect(() => { try { setSkills(JSON.parse(localStorage.getItem(key) ?? '[]')); } catch { setSkills([]); } }, [key]);
  function save(items: Skill[]) { localStorage.setItem(key, JSON.stringify(items)); setSkills(items); }
  return <div className="stack">
    <Back to="workspace">返回工作台</Back>
    <Heading title="技能库" detail="导入 Markdown 技能说明并在此浏览器查看。" action={<label className="ant-btn ant-btn-primary upload-label"><UploadOutlined /> 导入技能
      <input type="file" accept=".md,.markdown,text/markdown" aria-label="导入技能" onChange={async event => {
        const file = event.currentTarget.files?.[0]; event.currentTarget.value = ''; if (!file) return;
        setError('');
        try {
          if (file.size > 512000 || !/\.(md|markdown)$/i.test(file.name)) throw new Error('请选择不超过 500 KB 的 Markdown 文件');
          save([...skills, { id: newId(), name: file.name, content: await file.text() }]);
        } catch (failure) { setError(errorMessage(failure)); }
      }} />
    </label>} />
    {error && <Alert type="error" showIcon message={error} />}
    <Card><List dataSource={skills} locale={{ emptyText: '暂无导入的技能' }} renderItem={item => <List.Item actions={[
      <Button key="view" type="link" onClick={() => setView(item)}>查看</Button>,
      <Popconfirm key="remove" title="删除此技能说明？" onConfirm={() => save(skills.filter(skill => skill.id !== item.id))}>
        <Button danger type="link">删除</Button>
      </Popconfirm>
    ]}>{item.name}</List.Item>} /></Card>
    {view && <Modal open title={view.name} width={740} onCancel={() => setView(undefined)} footer={<Button onClick={() => setView(undefined)}>关闭</Button>}><div className="prose">{view.content}</div></Modal>}
  </div>;
}

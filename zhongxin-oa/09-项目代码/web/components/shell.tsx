'use client';

import dynamic from 'next/dynamic';
import { useEffect, useState, type ReactNode } from 'react';
import { Alert, App, Avatar, Badge, Breadcrumb, Button, ConfigProvider, Dropdown, Form, Input, List, Modal, Select, Space, Spin, Tabs, Tag } from 'antd';
import zhCN from 'antd/locale/zh_CN';
import { ApartmentOutlined, AppstoreOutlined, BellOutlined, FileTextOutlined, FolderOutlined, IdcardOutlined, LockOutlined, MobileOutlined, SafetyCertificateOutlined, SwapOutlined, TeamOutlined, UserOutlined } from '@ant-design/icons';
import { api, ApiError, customerPath, errorMessage, useList } from '../lib/api';
import { roleName, timeLabel, type DemoAccount, type Notification, type Session } from '../lib/model';
import { DataState, Heading, type Scope } from './common';
import { Workspace, Utilities } from './utilities';
const loadingPage = () => <DataState loading />;
const Clients = dynamic(() => import('./business').then(module => module.Clients), { loading: loadingPage });
const Contracts = dynamic(() => import('./business').then(module => module.Contracts), { loading: loadingPage });
const Projects = dynamic(() => import('./business').then(module => module.Projects), { loading: loadingPage });
const ApprovalDetail = dynamic(() => import('./business').then(module => module.ApprovalDetail), { loading: loadingPage });
const Users = dynamic(() => import('./management').then(module => module.Users), { loading: loadingPage });
const Permissions = dynamic(() => import('./management').then(module => module.Permissions), { loading: loadingPage });
const Flows = dynamic(() => import('./flows').then(module => module.Flows), { loading: loadingPage });
const Finance = dynamic(() => import('./finance').then(module => module.Finance), { loading: loadingPage });
const Profile = dynamic(() => import('./profile').then(module => module.Profile), { loading: loadingPage });

function readRoute() {
  const hash = window.location.hash.replace(/^#\/?/, '');
  const aliases: Record<string, string> = {
    'business/customers': 'customers', 'business/projects': 'projects', 'workspace/contracts': 'contracts',
    'business/finance': 'finance', 'profile': 'my', 'manage/flows': 'flows',
    'workspace/schedule': 'schedule', 'workspace/contacts': 'contacts', 'workspace/recordings': 'recordings',
    'workspace/knowledge': 'knowledge', 'workspace/reports': 'reports', 'assistant/skills': 'skills',
    'manage/users': 'users', 'manage/permissions': 'permissions', 'manage/perms': 'permissions'
  };
  const alias = Object.keys(aliases).find(key => hash === key || hash.startsWith(key + '/'));
  return (alias ? aliases[alias] + hash.slice(alias.length) : hash) || 'workspace';
}

function Brand({ link = false }: { link?: boolean }) {
  const mark = <><span className="brand-emblem" aria-hidden="true" />OAI</>;
  return link ? <a className="brand" href="#workspace" aria-label="OAI 工作台">{mark}</a> : <div className="brand">{mark}</div>;
}

function SignIn({ session, onLogin, accounts, offline, retry }: {
  session?: Session; onLogin: (session: Session) => void; accounts: DemoAccount[]; offline?: string; retry: () => void;
}) {
  const [method, setMethod] = useState('password');
  const [form] = Form.useForm();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [smsSent, setSmsSent] = useState(false);
  const forced = session?.user.mustChangePassword;
  async function login(body: Record<string, string>, demo = false) {
    setBusy(true);
    setError('');
    try {
      if (forced) {
        await api('/auth/change-password', 'POST', { password: body.password });
        onLogin(await api<Session>('/me'));
      } else {
        onLogin(await api<Session>(demo ? '/auth/demo' : method === 'password' ? '/auth/password' : '/auth/sms/verify', 'POST', body));
      }
    } catch (failure) { setError(errorMessage(failure)); }
    finally { setBusy(false); }
  }

  return <div className="auth-screen">
    <a className="auth-mobile" href="/mobile/"><MobileOutlined /> 手机端</a>
    <section className="auth-card">
      <Brand />
      <h1>{forced ? '设置新密码' : '登录 OAI'}</h1>
      <p className="muted">{forced ? '首次登录，请为账号设置新密码。' : '使用你的账号进入工作台。'}</p>
      {offline && <Alert className="form-error" type="warning" showIcon message={offline} action={<Button size="small" onClick={retry}>重试</Button>} />}
      {error && <Alert className="form-error" type="error" showIcon message={error} />}
      {!forced && <Tabs activeKey={method} onChange={key => { setMethod(key); setError(''); form.resetFields(); }} items={[
        { key: 'password', label: '用户名登录' }, { key: 'sms', label: '短信登录' }
      ]} />}
      <Form form={form} layout="vertical" onFinish={values => login(values)}>
        {!forced && method === 'password' && <Form.Item name="username" label="用户名" rules={[{ required: true, message: '请输入用户名' }]}><Input prefix={<UserOutlined />} autoComplete="username" /></Form.Item>}
        {(forced || method === 'password') && <Form.Item name="password" label={forced ? '新密码' : '密码'} rules={[{ required: true, message: '请输入密码' }]}><Input.Password prefix={<LockOutlined />} autoComplete={forced ? 'new-password' : 'current-password'} /></Form.Item>}
        {!forced && method === 'sms' && <>
          <Form.Item name="phone" label="手机号" rules={[{ required: true, message: '请输入手机号' }]}><Input type="tel" autoComplete="tel" /></Form.Item>
          <Form.Item label="验证码" required>
            <Space.Compact block>
              <Form.Item name="code" noStyle rules={[{ required: true, message: '请输入验证码' }]}><Input inputMode="numeric" autoComplete="one-time-code" /></Form.Item>
              <Button disabled={busy} onClick={async () => {
                const phone = form.getFieldValue('phone');
                if (!phone) { form.validateFields(['phone']).catch(() => {}); return; }
                setBusy(true);
                setError('');
                try { await api('/auth/sms/challenges', 'POST', { phone }); setSmsSent(true); }
                catch (failure) { setError(errorMessage(failure)); }
                finally { setBusy(false); }
              }}>{smsSent ? '重新发送' : '获取验证码'}</Button>
            </Space.Compact>
          </Form.Item>
        </>}
        <Button block type="primary" htmlType="submit" loading={busy}>{forced ? '保存并继续' : '登录'}</Button>
      </Form>
      {!forced && accounts.length > 0 && <div className="demo-picker">
        <h2>演示身份</h2>
        <DemoChoices accounts={accounts} choose={username => login({ username }, true)} busy={busy} />
      </div>}
    </section>
  </div>;
}

function DemoChoices({ accounts, choose, busy, current, customers = [] }: {
  accounts: DemoAccount[]; choose: (username: string) => void; busy: boolean; current?: string; customers?: Session['customers'];
}) {
  return <div className="demo-choices">{accounts.map(account => {
    const caption = account.customerName ?? customers.find(customer => customer.id === account.customerId)?.name ?? account.customerId;
    return <button className="demo-account" key={account.username} type="button" aria-pressed={current === account.username} disabled={busy}
      onClick={() => choose(account.username)}>
      <Avatar className="avatar" size={34}>{account.name.slice(-2)}</Avatar>
      <span><strong>{account.name}</strong><small>{caption ? caption + ' · ' : ''}{roleName[account.role]}</small></span>
      {current === account.username && <Tag bordered={false} color="red">当前身份</Tag>}
    </button>;
  })}</div>;
}

type NavItem = { key: string; label: string; icon: ReactNode; permissions?: string[] };
const businessNav: NavItem[] = [
  { key: 'workspace', label: '工作台', icon: <AppstoreOutlined /> },
  { key: 'customers', label: '客户管理', icon: <TeamOutlined /> },
  { key: 'projects', label: '项目管理', icon: <FolderOutlined /> },
  { key: 'contracts', label: '合同管理', icon: <FileTextOutlined /> }
];
const adminNav: NavItem[] = [
  { key: 'flows', label: '流程管理', icon: <ApartmentOutlined />, permissions: ['flows'] },
  { key: 'users', label: '用户管理', icon: <IdcardOutlined />, permissions: ['users'] },
  { key: 'permissions', label: '权限管理', icon: <SafetyCertificateOutlined /> }
];
const personalNav = [{ key: 'my', label: '我的', icon: <UserOutlined /> }];
const otherLabels: Record<string, string> = {
  finance: '财务资金', schedule: '日程', contacts: '通讯录', knowledge: '知识库',
  reports: '报告中心', recordings: '录音纪要', skills: '技能库', approval: '审批详情'
};

function mainSection(section: string, query: URLSearchParams) {
  const from = query.get('from');
  if (from && ['approval', 'customers', 'contracts'].includes(section)) {
    const [parent, search] = from.split('?');
    return mainSection(parent.split('/')[0], new URLSearchParams(search));
  }
  return otherLabels[section] ? 'workspace' : section;
}

function WorkArea({ scope, route, allowed }: { scope: Scope; route: string; allowed: NavItem[] }) {
  const [pathname, search] = route.split('?');
  const query = new URLSearchParams(search);
  const [section, id, tab] = pathname.split('/').map(part => {
    try { return decodeURIComponent(part); } catch { return part; }
  });
  const from = query.get('from') ?? undefined;
  if (adminNav.some(item => item.key === section) && !allowed.some(item => item.key === section)) {
    return <><Heading title={adminNav.find(item => item.key === section)?.label ?? '管理'} /><Alert type="warning" showIcon message="当前身份无权访问此页面" action={<Button href="#workspace">返回工作台</Button>} /></>;
  }
  if (!scope.customerId) return <Alert type="warning" showIcon message="当前账号暂无可访问客户" />;
  switch (section) {
    case 'workspace': return <Workspace scope={scope} />;
    case 'customers': return <Clients scope={scope} id={id} from={from} />;
    case 'projects': return <Projects scope={scope} id={id} tab={tab} />;
    case 'contracts': return <Contracts scope={scope} id={id} from={from} />;
    case 'approval': return <ApprovalDetail scope={scope} id={id} from={from} />;
    case 'flows': return <Flows scope={scope} id={id} template={query.get('template') ?? undefined} />;
    case 'users': return <Users scope={scope} />;
    case 'permissions': return <Permissions scope={scope} />;
    case 'finance': return <Finance scope={scope} initialTab={id} />;
    case 'my': return <Profile scope={scope} section={id} />;
    case 'schedule':
    case 'contacts':
    case 'knowledge':
    case 'reports':
    case 'recordings':
    case 'skills': return <Utilities scope={scope} section={section} />;
    default: return <Alert type="warning" showIcon message="页面不存在" action={<Button href="#workspace">返回工作台</Button>} />;
  }
}

function SignedIn({ session, route, accounts, customerId, setCustomer, setSession, navigate }: {
  session: Session; route: string; accounts: DemoAccount[]; customerId: string; setCustomer: (id: string) => void;
  setSession: (session?: Session) => void; navigate: (route: string) => void;
}) {
  const [switching, setSwitching] = useState(false);
  const [busy, setBusy] = useState(false);
  const [switchError, setSwitchError] = useState('');
  const [showMessages, setShowMessages] = useState(false);
  async function reloadProfile() {
    try { setSession(await api<Session>('/me')); }
    catch (failure) { if (failure instanceof ApiError && failure.status === 401) setSession(); }
  }
  const { message } = App.useApp();
  const permissions = session.permissionsByCustomer?.[customerId] ?? (customerId === session.user.customerId ? session.permissions : []);
  const scope: Scope = { session, customerId, permissions, path: resource => customerPath(customerId, resource), navigate, reloadProfile };
  const available = adminNav.filter(item => item.permissions
    ? item.permissions.some(key => permissions.includes(key)) || session.user.role === 'hq_admin'
    : session.user.role !== 'employee');
  const [pathname, search] = route.split('?');
  const section = pathname.split('/')[0];
  const active = mainSection(section, new URLSearchParams(search));
  const currentLabel = otherLabels[section] ?? [...businessNav, ...adminNav, ...personalNav].find(item => item.key === section)?.label ?? '工作台';
  const customer = session.customers.find(item => item.id === customerId);
  const notifications = useList<Notification>(customerId ? scope.path('/notifications') : undefined);
  const unread = notifications.items.filter(item => !item.read).length;
  useEffect(() => {
    const timer = window.setInterval(notifications.refresh, 30000);
    return () => window.clearInterval(timer);
  }, [customerId]);

  function nav(items: NavItem[]) {
    return items.map(item => <a key={item.key} href={'#' + item.key}
      aria-current={active === item.key ? 'page' : undefined}>{item.icon}<span>{item.label}</span></a>);
  }

  async function logout() {
    try { await api('/auth/logout', 'POST', {}); setSession(); }
    catch (failure) { message.error(errorMessage(failure)); }
  }

  return <div className="shell">
    <aside className="sidebar">
      <Brand link />
      <nav aria-label="主导航">
        <div className="nav-group">{nav(businessNav)}</div>
        {available.length > 0 && <div className="nav-group"><p>管理</p>{nav(available)}</div>}
        <div className="nav-group profile-nav">{nav(personalNav)}</div>
      </nav>
    </aside>
    <div className="main-shell">
      <header className="topbar">
        <div className="top-context">
          {session.customers.length > 1 ? <Select className="customer-switch" aria-label="切换客户" value={customerId} onChange={setCustomer}
            options={session.customers.map(item => ({ value: item.id, label: item.name }))} /> : <span className="customer-label">{customer?.name}</span>}
          <Breadcrumb items={[{ title: currentLabel }]} />
        </div>
        <Space size={8} wrap>
          <Button icon={<MobileOutlined />} href="/mobile/">手机端</Button>
          {accounts.length > 0 && <Button icon={<SwapOutlined />} onClick={() => { setSwitchError(''); setSwitching(true); }}>切换身份</Button>}
          <Badge count={unread} size="small"><Button aria-label="消息通知" icon={<BellOutlined />} onClick={() => { notifications.refresh(); setShowMessages(true); }} /></Badge>
          <Dropdown menu={{ items: [{ key: 'my', label: '我的', icon: <UserOutlined /> }, { key: 'logout', label: '退出登录' }],
            onClick: ({ key }) => key === 'logout' ? void logout() : navigate('my') }} trigger={['click']}>
            <Button type="text" className="identity-chip" aria-label="账号菜单"><Avatar size={29} className="avatar">{session.user.name.slice(-2)}</Avatar><span>{session.user.name}</span></Button>
          </Dropdown>
        </Space>
      </header>
      <main id="main-content" tabIndex={-1} className="content"><WorkArea key={session.user.id + ':' + customerId} scope={scope} route={route} allowed={available} /></main>
    </div>
    <Modal open={switching} title="切换身份" footer={<Button onClick={() => setSwitching(false)}>关闭</Button>} onCancel={() => setSwitching(false)}>
      {switchError && <Alert className="form-error" type="error" showIcon message={switchError} />}
      <DemoChoices accounts={accounts} customers={session.customers} busy={busy} current={session.user.username} choose={async username => {
        setBusy(true);
        setSwitchError('');
        try { setSession(await api<Session>('/auth/demo', 'POST', { username })); setSwitching(false); }
        catch (failure) { setSwitchError(errorMessage(failure)); }
        finally { setBusy(false); }
      }} />
    </Modal>
    <Modal open={showMessages} title="消息通知" footer={<Button onClick={() => setShowMessages(false)}>关闭</Button>} onCancel={() => setShowMessages(false)}>
      <DataState loading={notifications.loading} error={notifications.error}>
        <List dataSource={notifications.items} locale={{ emptyText: '暂无消息' }} renderItem={item => <List.Item actions={[
          <Button key="view" type="link" onClick={async () => {
            try {
              if (!item.read) await api(scope.path('/notifications/' + item.id + '/read'), 'POST', {});
              notifications.refresh();
              if (item.approvalId) {
                setShowMessages(false);
                navigate('approval/' + encodeURIComponent(item.approvalId) + '?from=' + encodeURIComponent(route));
              }
            } catch (failure) { message.error(errorMessage(failure)); }
          }}>{item.approvalId ? '查看审批' : '标为已读'}</Button>
        ]}><List.Item.Meta title={<Space>{!item.read && <Badge status="processing" />}{item.title}</Space>}
          description={<><div>{item.body}</div><small>{timeLabel(item.createdAt)}</small></>} /></List.Item>} />
      </DataState>
    </Modal>
  </div>;
}

function SessionRoot() {
  const [route, setRoute] = useState('workspace');
  const [session, setSessionState] = useState<Session>();
  const [customerId, setCustomerId] = useState('');
  const [initializing, setInitializing] = useState(true);
  const [offline, setOffline] = useState<string>();
  const demo = useList<DemoAccount>('/auth/demo-accounts');

  function setSession(next?: Session) {
    setSessionState(next);
    if (!next) { setCustomerId(''); return; }
    const stored = localStorage.getItem('oai-customer:' + next.user.id);
    const available = next.customers.map(item => item.id);
    setCustomerId(current => [current, stored, next.user.customerId, available[0]].find(id => id && available.includes(id)) ?? '');
  }

  async function restore() {
    setInitializing(true);
    setOffline(undefined);
    try { setSession(await api<Session>('/me')); }
    catch (failure) {
      if (!(failure instanceof ApiError && failure.status === 401)) setOffline(errorMessage(failure));
    } finally { setInitializing(false); }
  }

  useEffect(() => {
    setRoute(readRoute());
    const onHash = () => { setRoute(readRoute()); window.scrollTo(0, 0); };
    window.addEventListener('hashchange', onHash);
    void restore();
    return () => window.removeEventListener('hashchange', onHash);
  }, []);

  const navigate = (target: string) => { window.location.hash = target; };
  if (initializing) return <div className="auth-screen"><Spin size="large" /></div>;
  if (!session || session.user.mustChangePassword) return <SignIn session={session} onLogin={setSession} accounts={demo.items} offline={offline} retry={restore} />;
  return <SignedIn key={session.user.id} session={session} route={route} accounts={demo.items} customerId={customerId} setSession={setSession}
    setCustomer={id => { setCustomerId(id); localStorage.setItem('oai-customer:' + session.user.id, id); }} navigate={navigate} />;
}

export function Oai() {
  return <ConfigProvider locale={zhCN} theme={{ token: {
    colorPrimary: '#c91523', colorLink: '#b91725', colorText: '#252525', colorTextSecondary: '#626268',
    colorBorder: '#dedee1', colorBorderSecondary: '#ececef', borderRadius: 8, controlHeight: 36,
    fontFamily: 'Inter, -apple-system, BlinkMacSystemFont, "PingFang SC", "Microsoft YaHei", sans-serif'
  }, components: { Table: { headerBg: '#fafafa', headerColor: '#5f5f65' }, Card: { borderRadiusLG: 13 } } }}>
    <App><a href="#main-content" className="skip-link" onClick={event => {
    event.preventDefault(); document.getElementById('main-content')?.focus();
  }}>跳到主内容</a><SessionRoot /></App>
  </ConfigProvider>;
}

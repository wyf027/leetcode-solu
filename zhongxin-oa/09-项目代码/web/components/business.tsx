'use client';

import { useState, type ReactNode } from 'react';
import { Button, Card, Descriptions, Form, Input, InputNumber, List, Modal, Segmented, Select, Space, Table, Tabs, Tag, Timeline } from 'antd';
import { FileTextOutlined, PlusOutlined } from '@ant-design/icons';
import { api, fileUrl, useList, useResource } from '../lib/api';
import { categories, money, newId, timeLabel, type Approval, type Client, type Contract, type Flow, type Member, type Project } from '../lib/model';
import { ActionLink, ApplicationField, Back, byName, DataState, FormModal, Heading, Search, searchMatch, SelectField, Status, TextField, useAction, type Scope } from './common';

const rowId = (id: string) => encodeURIComponent(id);
const sourceRoute = (from: string) => '?from=' + encodeURIComponent(from);
const memberPath = '/members';

function memberDefault(scope: Scope) {
  return scope.session.user.customerId === scope.customerId ? scope.session.user.id : undefined;
}

function canManage(scope: Scope) {
  return scope.session.user.role === 'hq_admin' || scope.permissions.includes('enterprise');
}

function canWork(scope: Scope) {
  return canManage(scope) || scope.permissions.includes('projects');
}

function canEdit(scope: Scope, ownerId: string) {
  return canManage(scope) || (canWork(scope) && scope.session.user.id === ownerId);
}

function NewCustomer({ scope, close, saved }: { scope: Scope; close: () => void; saved: (client: Client) => void | Promise<void> }) {
  const members = useList<Member>(scope.path(memberPath));
  const own = scope.session.user;
  const owners = canManage(scope) ? members.items : [own];
  return <FormModal title="新建客户" close={close} initial={{ ownerId: memberDefault(scope) }} submit={async values => {
    const client = await api<Client>(scope.path('/clients'), 'POST', values);
    void scope.reloadProfile();
    await saved(client);
  }}>
    <TextField name="name" label="客户名称" required />
    <SelectField name="ownerId" label="销售负责人" options={byName(owners)} required disabled={!canManage(scope)} />
    <TextField name="basis" label="建档依据" multiline required />
    <TextField name="contact" label="联系方式" />
  </FormModal>;
}

function AddFollowup({ scope, client, projectId, close, saved }: {
  scope: Scope; client: Client; projectId?: string; close: () => void; saved: () => void;
}) {
  return <FormModal title="记录跟进" close={close} submit={async values => {
    await api(scope.path('/clients/' + rowId(client.id) + '/followups'), 'POST', { ...values, projectId }); saved();
  }}>
    <TextField name="result" label="本次沟通结果" multiline required />
    <TextField name="next" label="下一步" multiline required />
    <TextField name="nextDate" label="下次跟进日期" type="date" />
  </FormModal>;
}

function ClientTable({ items, from, action }: { items: Client[]; from?: string; action?: (client: Client) => ReactNode }) {
  return <Table rowKey="id" scroll={{ x: 620 }} dataSource={items} locale={{ emptyText: '暂无客户' }} columns={[
    { title: '客户名称', render: (_, client) => <ActionLink to={'customers/' + rowId(client.id) + (from ? sourceRoute(from) : '')}>{client.name}</ActionLink> },
    { title: '销售负责人', dataIndex: 'ownerName', render: value => value || '—' },
    { title: '联系方式', dataIndex: 'contact', render: value => value || '—' },
    { title: '最近跟进', render: (_, client) => typeof client.latestFollowup === 'string' ? client.latestFollowup : client.latestFollowup?.result || '暂无跟进' },
    ...(action ? [{ title: '操作', render: (_: unknown, client: Client) => action(client) }] : [])
  ]} />;
}

export function Clients({ scope, id, from }: { scope: Scope; id?: string; from?: string }) {
  return id ? <ClientDetail key={id} scope={scope} id={id} from={from} /> : <ClientList scope={scope} />;
}

function ClientList({ scope }: { scope: Scope }) {
  const records = useList<Client>(scope.path('/clients'));
  const [query, setQuery] = useState('');
  const [creating, setCreating] = useState(false);
  return <div className="stack">
    <Heading title="客户管理" action={canWork(scope) && <Button type="primary" icon={<PlusOutlined />} onClick={() => setCreating(true)}>新建客户</Button>} />
    <Card>
      <div className="filters"><Search value={query} onChange={setQuery} placeholder="搜索客户名称、负责人或联系方式" /></div>
      <DataState loading={records.loading} error={records.error}>
        <ClientTable items={records.items.filter(client => searchMatch(query, client.name, client.ownerName, client.contact))} />
      </DataState>
    </Card>
    {creating && <NewCustomer scope={scope} close={() => setCreating(false)} saved={() => records.refresh()} />}
  </div>;
}

function ClientDetail({ scope, id, from }: { scope: Scope; id: string; from?: string }) {
  const record = useResource<Client>(scope.path('/clients/' + rowId(id)));
  const contracts = useList<Contract>(scope.path('/contracts'));
  const [following, setFollowing] = useState(false);
  const client = record.data;
  const projectId = from?.startsWith('projects/') ? decodeURIComponent(from.split('/')[1]) : undefined;
  const project = useResource<Project>(projectId ? scope.path('/projects/' + rowId(projectId)) : undefined);
  const latest = client && typeof client.latestFollowup === 'object' ? client.latestFollowup : client?.followups?.[0];
  return <div className="stack">
    <Back to={from ?? 'customers'}>{from ? '返回项目' : '返回客户管理'}</Back>
    <DataState loading={record.loading} error={record.error}>
      {client && <>
        <Heading title={client.name} detail="客户详情" action={canEdit(scope, client.ownerId) && !project.data?.closed && <Button type="primary" onClick={() => setFollowing(true)}>记录跟进</Button>} />
        <div className="detail-grid">
          <Card title="基本资料"><Descriptions column={1} items={[
            { key: 'owner', label: '销售负责人', children: client.ownerName || '—' },
            { key: 'contact', label: '联系方式', children: client.contact || '—' },
            { key: 'basis', label: '建档依据', children: client.basis || '—' }
          ]} /></Card>
          <Card title="最近跟进"><Descriptions column={1} items={[
            { key: 'result', label: '沟通结果', children: latest?.result || (typeof client.latestFollowup === 'string' ? client.latestFollowup : '暂无跟进') },
            { key: 'next', label: '下一步', children: latest?.next || '—' },
            { key: 'date', label: '下次跟进', children: latest?.nextDate || '—' }
          ]} /></Card>
        </div>
        <Card title="跟进历史">
          {client.followups?.length ? <Timeline items={client.followups.map(item => ({ children: <div><strong>{item.result}</strong><div>{item.next}</div><small className="muted">{timeLabel(item.at)} {item.by}</small></div> }))} />
            : <DataState empty="暂无跟进记录" />}
        </Card>
        <Card title="关联合同">
          <DataState loading={contracts.loading} error={contracts.error}><ContractTable items={contracts.items.filter(item => item.clientId === id)} from={'customers/' + rowId(id) + (from ? sourceRoute(from) : '')} /></DataState>
        </Card>
        {following && <AddFollowup scope={scope} client={client} projectId={projectId} close={() => setFollowing(false)} saved={record.refresh} />}
      </>}
    </DataState>
  </div>;
}

export function Projects({ scope, id, tab }: { scope: Scope; id?: string; tab?: string }) {
  return id ? <ProjectDetail key={id} scope={scope} id={id} tab={tab} /> : <ProjectList scope={scope} />;
}

function ProjectList({ scope }: { scope: Scope }) {
  const projects = useList<Project>(scope.path('/projects'));
  const members = useList<Member>(canManage(scope) ? scope.path(memberPath) : undefined);
  const [query, setQuery] = useState('');
  const [stage, setStage] = useState('全部项目');
  const [creating, setCreating] = useState(false);
  const own = scope.session.user;
  const items = projects.items.filter(item => searchMatch(query, item.name, item.number, item.id, item.ownerName) &&
    (stage === '全部项目' || (stage === '已关闭') === Boolean(item.closed)));
  return <div className="stack">
    <Heading title="项目管理" action={canWork(scope) && <Button type="primary" icon={<PlusOutlined />} onClick={() => setCreating(true)}>新建项目</Button>} />
    <Card>
      <div className="filters"><Segmented value={stage} options={['全部项目', '进行中', '已关闭']} onChange={setStage} /><Search value={query} onChange={setQuery} placeholder="搜索项目名称、编号或负责人" /></div>
      <DataState loading={projects.loading} error={projects.error}>
        <Table rowKey="id" scroll={{ x: 610 }} dataSource={items} locale={{ emptyText: '暂无项目' }} columns={[
          { title: '项目', render: (_, project) => <div><ActionLink to={'projects/' + rowId(project.id)}>{project.name}</ActionLink>{project.number && <div className="muted">{project.number}</div>}</div> },
          { title: '负责人', dataIndex: 'ownerName' },
          { title: '状态', render: (_, project) => <Tag bordered={false} color={project.closed ? 'default' : 'green'}>{project.closed ? '已关闭' : project.stage || '进行中'}</Tag> },
          { title: '进展摘要', dataIndex: 'summary', render: value => value || '—' }
        ]} />
      </DataState>
    </Card>
    {creating && <FormModal title="新建项目" initial={{ ownerId: memberDefault(scope) }} close={() => setCreating(false)} submit={async values => {
      await api(scope.path('/projects'), 'POST', values); projects.refresh();
    }}>
      <TextField name="name" label="项目名称" required />
      <SelectField name="ownerId" label="项目负责人" options={byName(canManage(scope) ? members.items.filter(member => member.projectEligible !== false) : [own])} required disabled={!canManage(scope)} />
      <TextField name="summary" label="项目说明" multiline />
    </FormModal>}
  </div>;
}

function ProjectDetail({ scope, id, tab }: { scope: Scope; id: string; tab?: string }) {
  const action = useAction();
  const record = useResource<Project>(scope.path('/projects/' + rowId(id)));
  const clients = useList<Client>(scope.path('/clients'));
  const contracts = useList<Contract>(scope.path('/contracts'));
  const approvals = useList<Approval>(scope.path('/approvals?projectId=' + rowId(id)));
  const [modal, setModal] = useState('');
  const [followup, setFollowup] = useState<Client>();
  const project = record.data;
  const base = 'projects/' + rowId(id);
  const active = ['overview', 'clients', 'contracts', 'approvals'].includes(tab ?? '') ? tab! : 'overview';
  const write = Boolean(project && !project.closed && canWork(scope) && canEdit(scope, project.ownerId));
  const close = () => setModal('');
  if (!project) return <div className="stack"><Back to="projects">返回项目管理</Back><DataState loading={record.loading} error={record.error} /></div>;

  const clientItems = clients.items.filter(item => project.clientIds?.includes(item.id));
  const contractItems = contracts.items.filter(item => item.projectId === id);
  const approvalItems = approvals.items.filter(item => item.projectId === id);
  async function updateClients(ids: string[]) {
    await api(scope.path('/projects/' + rowId(id)), 'PUT', { clientIds: ids });
    record.refresh();
  }
  return <div className="stack">
    <Back to="projects">返回项目管理</Back>
    <Heading title={project.name} detail={project.number || project.id} action={<Tag bordered={false} color={project.closed ? 'default' : 'green'}>{project.closed ? '已关闭' : project.stage || '进行中'}</Tag>} />
    <Card>
      <Tabs activeKey={active} onChange={key => scope.navigate(base + '/' + key)} items={[
        { key: 'overview', label: '概况', children: <>
          <div className="section-bar"><h2>项目概况</h2>{write && <Button type="primary" onClick={() => setModal('progress')}>记录进展</Button>}</div>
          <Descriptions column={{ xs: 1, sm: 2 }} items={[
            { key: 'owner', label: '负责人', children: project.ownerName || '—' },
            { key: 'stage', label: '项目阶段', children: project.stage || '—' },
            { key: 'summary', label: '进展摘要', children: project.summary || '—' },
            { key: 'risk', label: '风险', children: project.risk || '—' }
          ]} />
          <div className="section-bar section-top"><h2>进展历史</h2></div>
          {project.progress?.length ? <Timeline items={project.progress.map(item => ({ children: <div><strong>{item.stage}</strong><div>{item.summary}</div><div>{item.risk}</div><small className="muted">{timeLabel(item.at)} {item.by}</small></div> }))} /> : <DataState empty="暂无进展记录" />}
        </> },
        { key: 'clients', label: '客户', children: <>
          <div className="section-bar"><h2>关联客户</h2>{write && <Space wrap><Button onClick={() => setModal('associate')}>关联已有客户</Button><Button type="primary" onClick={() => setModal('create-client')}>新增客户</Button></Space>}</div>
          <DataState loading={clients.loading} error={clients.error}><ClientTable items={clientItems} from={base + '/clients'}
            action={write ? client => <Button type="link" onClick={() => setFollowup(client)}>记录跟进</Button> : undefined} /></DataState>
        </> },
        { key: 'contracts', label: '合同', children: <>
          <div className="section-bar"><h2>关联合同</h2>{write && <Button type="primary" onClick={() => setModal('contract')}>登记合同</Button>}</div>
          <DataState loading={contracts.loading} error={contracts.error}><ContractTable items={contractItems} from={base + '/contracts'} /></DataState>
        </> },
        { key: 'approvals', label: '审批', children: <>
          <div className="section-bar"><h2>关联审批</h2>{write && <Button type="primary" onClick={() => setModal('approval')}>发起申请</Button>}</div>
          <DataState loading={approvals.loading} error={approvals.error}><ApprovalTable items={approvalItems} from={base + '/approvals'} /></DataState>
        </> }
      ]} />
    </Card>
    {modal === 'progress' && <FormModal title="记录项目进展" initial={{ stage: project.stage, summary: project.summary, risk: project.risk }}
      close={close} submit={async values => {
        await api(scope.path('/projects/' + rowId(id) + '/progress'), 'POST', { ...values, closed: values.stage === '已关闭' }); record.refresh();
      }}>
      <SelectField name="stage" label="项目阶段" required options={Array.from(new Set([project.stage, '进行中', '立项', '洽谈中', '交付中', '已关闭'].filter(Boolean))).map(value => ({ value, label: value }))} />
      <TextField name="summary" label="进展摘要" multiline required />
      <TextField name="risk" label="风险" multiline />
    </FormModal>}
    {modal === 'associate' && <FormModal title="关联已有客户" close={close} initial={{ clientIds: project.clientIds }} submit={values => updateClients(values.clientIds ?? [])}>
      <SelectField name="clientIds" label="客户档案" multiple options={byName(clients.items)} />
    </FormModal>}
    {modal === 'create-client' && <NewCustomer scope={scope} close={close} saved={async client => {
      clients.refresh();
      await action.run(() => updateClients([...(project.clientIds ?? []), client.id]), undefined, '客户已创建并关联');
    }} />}
    {modal === 'contract' && <NewContract scope={scope} project={project} close={close} saved={contracts.refresh} />}
    {modal === 'approval' && <Apply scope={scope} project={project} close={close} onSaved={approval => {
      approvals.refresh(); scope.navigate('approval/' + rowId(approval.id) + sourceRoute(base + '/approvals'));
    }} />}
    {followup && <AddFollowup scope={scope} client={followup} projectId={id} close={() => setFollowup(undefined)} saved={clients.refresh} />}
  </div>;
}

function ApprovalTable({ items, from }: { items: Approval[]; from: string }) {
  return <Table rowKey="id" scroll={{ x: 570 }} dataSource={items} locale={{ emptyText: '暂无关联审批' }} columns={[
    { title: '审批标题', render: (_, approval) => <div><ActionLink to={'approval/' + rowId(approval.id) + sourceRoute(from)}>{approval.title}</ActionLink><div className="muted">{approval.number}</div></div> },
    { title: '流程', dataIndex: 'flowName' }, { title: '发起人', dataIndex: 'applicantName' },
    { title: '审批状态', render: (_, approval) => <Status value={approval.status} /> },
    { title: '发起时间', render: (_, approval) => timeLabel(approval.createdAt) }
  ]} />;
}

function Apply({ scope, project, close, onSaved }: { scope: Scope; project: Project; close: () => void; onSaved: (approval: Approval) => void }) {
  const flows = useList<Flow>(scope.path('/flows'));
  const [flow, setFlow] = useState<Flow>();
  const [requestId] = useState(() => newId());
  if (flow) return <FormModal title={flow.name + ' · 发起申请'} close={close} label="提交申请" submit={async values => {
    onSaved(await api<Approval>(scope.path('/approvals'), 'POST', { flowId: flow.id, version: flow.version, title: values.title, values, projectId: project.id, requestId }));
  }}>
    <p className="muted form-context">关联项目 {project.name}</p>
    {!flow.fields?.some(field => field.id === 'title') && <TextField name="title" label="申请标题" required />}
    {flow.fields?.map(field => <ApplicationField key={field.id} field={field} path={scope.path('/files')} />)}
  </FormModal>;
  const visible = flows.items.filter(item => item.preset || (item.enabled && item.public));
  const groups = Array.from(new Set([...categories, ...visible.map(item => item.category)]));
  return <Modal open title="选择审批流程" width={680} footer={null} onCancel={close}>
      <DataState loading={flows.loading} error={flows.error} empty={!visible.length ? '暂无流程' : undefined}>
        {groups.map(category => <div className="template-group" key={category}>
          <h3>{category}</h3><div className="templates">{visible.filter(item => item.category === category).map(item =>
            <Button key={item.id} disabled={!item.enabled || !item.public} onClick={() => setFlow(item)}>
              {item.name}{!item.enabled ? ' · 未启用' : !item.public ? ' · 未开放' : ''}
            </Button>)}</div>
        </div>)}
      </DataState>
    </Modal>;
}

export function ApprovalDetail({ scope, id, from }: { scope: Scope; id?: string; from?: string }) {
  const record = useResource<Approval>(id ? scope.path('/approvals/' + rowId(id)) : undefined);
  const members = useList<Member>(scope.permissions.includes('users') ? scope.path('/users') : scope.path('/members'));
  const [decision, setDecision] = useState<'approve' | 'reject'>();
  const action = useAction();
  const approval = record.data;
  const back = from ?? 'workspace';
  return <div className="stack">
    <Back to={back}>{back.startsWith('projects/') ? '返回项目审批' : back.startsWith('contracts/') ? '返回合同详情' : '返回'}</Back>
    <DataState loading={record.loading} error={record.error} empty={!id ? '未找到审批' : undefined}>
      {approval && <>
        <Heading title={approval.title} detail={approval.number + ' · ' + approval.flowName} action={<Status value={approval.status} />} />
        <div className="detail-grid">
          <Card title="申请信息">
            <Descriptions column={1} items={[
              { key: 'applicant', label: '发起人', children: approval.applicantName },
              { key: 'created', label: '发起时间', children: timeLabel(approval.createdAt) },
              { key: 'round', label: '审批轮次', children: '第 ' + (approval.round ?? 1) + ' 轮' },
              ...(approval.fields ?? []).map(field => {
                const value = approval.values?.[field.id];
                return { key: field.id, label: field.label, children: field.type === 'attachment' && Array.isArray(value)
                  ? <Space wrap>{value.map((fileId, index) => <Button key={fileId} size="small" icon={<FileTextOutlined />} href={fileUrl(scope.path('/files'), fileId)} target="_blank" rel="noreferrer">{approval.attachments?.find(file => file.id === fileId)?.name ?? ('附件 ' + (index + 1))}</Button>)}</Space>
                  : value === undefined || value === null || value === '' ? '—' : field.type === 'money' ? money(String(value)) : String(value) };
              })
            ]} />
          </Card>
          <Card title="审批路径">
            {approval.steps?.length ? <Timeline items={approval.steps.map(step => ({
              color: step.status === 'pending' ? 'red' : step.status === 'approved' ? 'green' : 'gray',
              children: <div><strong>{step.label}</strong><div>{step.approverName || '待配置'} {(step.approverActive === false || step.accountActive === false || members.items.some(member => member.id === step.approverId && !member.active)) &&
                <Tag color="red" bordered={false}>账号已停用</Tag>}</div><Status value={step.status} /></div>
            }))} /> : <DataState empty="暂无审批节点" />}
          </Card>
        </div>
        <Card title="办理记录">
          <List dataSource={approval.history ?? []} locale={{ emptyText: '暂无办理记录' }} renderItem={item => <List.Item>
            <List.Item.Meta title={<>{item.by} <Status value={item.action === 'approve' ? 'approved' : item.action === 'reject' ? 'rejected' : item.action === 'submit' ? '提交申请' : item.action} /></>}
              description={<>{timeLabel(item.at)} {item.comment && <div>{item.comment}</div>}</>} />
          </List.Item>} />
          {(approval.canDecide || (approval.canRemind ?? (approval.status === 'pending' && approval.applicantId === scope.session.user.id))) &&
          <Space wrap className="section-top">
            {approval.canDecide && <><Button type="primary" onClick={() => setDecision('approve')}>同意</Button><Button danger onClick={() => setDecision('reject')}>驳回</Button></>}
            {(approval.canRemind ?? (approval.status === 'pending' && approval.applicantId === scope.session.user.id)) && <Button loading={action.busy}
              onClick={() => action.run(() => api(scope.path('/approvals/' + rowId(approval.id) + '/remind'), 'POST', {}), undefined, '已发送催办')}>催办{approval.currentApproverName ? ' · ' + approval.currentApproverName : ''}</Button>}
          </Space>}
        </Card>
        {decision && <FormModal title={decision === 'approve' ? '同意申请' : '驳回申请'} close={() => setDecision(undefined)} label="提交" submit={async values => {
          await api(scope.path('/approvals/' + rowId(approval.id) + '/decision'), 'POST', { action: decision, comment: values.comment ?? '', stepId: approval.currentStepId ?? approval.steps.find(step => step.status === 'pending')?.id }); record.refresh();
        }}><TextField name="comment" label="审批意见" multiline /></FormModal>}
      </>}
    </DataState>
  </div>;
}

export function ContractTable({ items, from }: { items: Contract[]; from?: string }) {
  return <Table rowKey="id" scroll={{ x: 830 }} dataSource={items} locale={{ emptyText: '暂无合同' }} columns={[
    { title: '合同名称 / 编号', render: (_, contract) => <div><ActionLink to={'contracts/' + rowId(contract.id) + (from ? sourceRoute(from) : '')}>{contract.name}</ActionLink><div className="muted">{contract.number}</div></div> },
    { title: '客户', dataIndex: 'clientName', render: value => value || '—' },
    { title: '合同金额', dataIndex: 'amount', render: value => money(value) },
    { title: '审批状态', render: (_, contract) => <Status value={contract.approvalStatus ?? '未关联'} /> },
    { title: '回款 / 风险', render: (_, contract) => <><Status value={contract.receiptStatus ?? '待核实'} /><div className="muted">{contract.risk || '—'}</div></> },
    { title: '首期未收', render: (_, contract) => contract.unpaid || contract.firstUnpaid || contract.firstUnpaidAmount ? money(contract.unpaid || contract.firstUnpaid || contract.firstUnpaidAmount) : '未核实' },
    { title: '责任人', dataIndex: 'ownerName', render: value => value || '—' },
    { title: '下一步', dataIndex: 'next', render: value => value || '—' }
  ]} />;
}

export function Contracts({ scope, id, from }: { scope: Scope; id?: string; from?: string }) {
  return id ? <ContractDetail key={id} scope={scope} id={id} from={from} /> : <ContractList scope={scope} />;
}

function ContractList({ scope }: { scope: Scope }) {
  const [query, setQuery] = useState('');
  const [filter, setFilter] = useState('all');
  const [creating, setCreating] = useState(false);
  const [submittedQuery, setSubmittedQuery] = useState('');
  const search = new URLSearchParams();
  if (submittedQuery) search.set('search', submittedQuery);
  if (filter !== 'all') search.set('filter', filter);
  const records = useList<Contract>(scope.path('/contracts?' + search.toString()));
  return <div className="stack">
    <Heading title="合同管理" action={canWork(scope) && <Button type="primary" icon={<PlusOutlined />} onClick={() => setCreating(true)}>登记合同</Button>} />
    <Card>
      <div className="filters">
        <Segmented value={filter} onChange={setFilter} options={[{ value: 'all', label: '全部合同' }, { value: 'approval', label: '审批中' }, { value: 'receipts', label: '回款待核实' }]} />
        <Input.Search aria-label="搜索合同名称、编号或客户" placeholder="搜索合同名称、编号或客户" value={query} allowClear onChange={event => {
          setQuery(event.target.value); if (!event.target.value) setSubmittedQuery('');
        }} onSearch={setSubmittedQuery} />
      </div>
      <DataState loading={records.loading} error={records.error}>
        <ContractTable items={records.items.filter(item => searchMatch(query, item.name, item.number, item.clientName))} />
      </DataState>
    </Card>
    {creating && <NewContract scope={scope} close={() => setCreating(false)} saved={records.refresh} />}
  </div>;
}

function ContractDetail({ scope, id, from }: { scope: Scope; id: string; from?: string }) {
  const record = useResource<Contract>(scope.path('/contracts/' + rowId(id)));
  const [allHistory, setAllHistory] = useState(false);
  const contract = record.data;
  const currentRoute = 'contracts/' + rowId(id) + (from ? sourceRoute(from) : '');
  return <div className="stack">
    <Back to={from ?? 'contracts'}>{from?.startsWith('projects/') ? '返回项目合同' : from?.startsWith('finance/') ? '返回财务资金' : from ? '返回客户详情' : '返回合同管理'}</Back>
    <DataState loading={record.loading} error={record.error}>
      {contract && <>
        <Heading title={contract.name} detail={contract.number} action={<Status value={contract.approvalStatus ?? '未关联审批'} />} />
        <div className="detail-grid">
          <Card title="合同资料">
            <Descriptions column={1} items={[
              { key: 'client', label: '客户', children: contract.clientName || '—' },
              { key: 'owner', label: '责任人', children: contract.ownerName || '—' },
              { key: 'basis', label: '登记依据', children: contract.basis || '—' },
              { key: 'risk', label: '风险', children: contract.risk || '—' },
              { key: 'next', label: '下一步', children: contract.next || '—' },
              { key: 'approval', label: '关联审批', children: contract.approvalId ? <ActionLink to={'approval/' + rowId(contract.approvalId) + sourceRoute(currentRoute)}>查看审批单</ActionLink> : '未关联审批' }
            ]} />
          </Card>
          <Card title="金额与回款">
            <Descriptions column={1} items={[
              { key: 'amount', label: '合同金额', children: money(contract.amount) },
              { key: 'first', label: '首期计划', children: money(contract.firstAmount) + (contract.firstDate ? ' · ' + contract.firstDate : '') },
              { key: 'receipt', label: '回款状态', children: <Status value={contract.receiptStatus ?? '待核实'} /> },
              { key: 'unpaid', label: '首期未收', children: contract.unpaid || contract.firstUnpaid || contract.firstUnpaidAmount ? money(contract.unpaid || contract.firstUnpaid || contract.firstUnpaidAmount) : '未核实' }
            ]} />
          </Card>
        </div>
        <Card title="合同动态" extra={(contract.history?.length ?? 0) > 4 && <Button type="link" onClick={() => setAllHistory(!allHistory)}>{allHistory ? '收起较早动态' : '展开较早动态'}</Button>}>
          {contract.history?.length ? <Timeline items={[...contract.history].reverse().slice(0, allHistory ? undefined : 4).map(item => ({ children: <><strong>{item.action}</strong><div className="muted">{timeLabel(item.at)} {item.by}</div></> }))} /> : <DataState empty="暂无合同动态" />}
        </Card>
      </>}
    </DataState>
  </div>;
}

function NewContract({ scope, project, close, saved }: { scope: Scope; project?: Project; close: () => void; saved: () => void }) {
  const clients = useList<Client>(scope.path('/clients'));
  const projects = useList<Project>(scope.path('/projects'));
  const members = useList<Member>(canManage(scope) ? scope.path(memberPath) : undefined);
  const contracts = useList<Contract>(scope.path('/contracts'));
  const [projectId, setProjectId] = useState(project?.id);
  const selectedProject = project ?? projects.items.find(item => item.id === projectId);
  const approvals = useList<Approval>(projectId ? scope.path('/approvals?projectId=' + rowId(projectId)) : undefined);
  const clientOptions = byName(clients.items.filter(item => !projectId || selectedProject?.clientIds?.includes(item.id)));
  const approvalOptions = approvals.items.filter(item => item.projectId === projectId &&
    (item.flowName?.includes('合同审批') || /contract/.test(item.flowKey ?? '')) && !contracts.items.some(contract => contract.approvalId === item.id))
    .map(item => ({ value: item.id, label: item.number + ' · ' + item.title }));
  const initial = { projectId: project?.id, clientId: project?.clientIds?.length === 1 ? project.clientIds[0] : undefined, ownerId: memberDefault(scope) };
  return <FormModal title="登记合同" width={620} close={close} initial={initial} submit={async values => {
    await api(scope.path('/contracts'), 'POST', { ...values, approvalId: projectId ? values.approvalId || undefined : undefined }); saved();
  }}>
    {project && <p className="muted form-context">关联项目 {project.name}</p>}
    <div className="form-grid">
      <TextField name="number" label="合同编号" required />
      <TextField name="name" label="合同名称" required />
      <Form.Item noStyle shouldUpdate>{({ setFieldValue }) => <Form.Item name="projectId" label="关联项目">
        <SelectProject disabled={Boolean(project)} items={projects.items.filter(item => !item.closed)} selected={project} onProject={value => {
          setProjectId(value); setFieldValue('clientId', undefined); setFieldValue('approvalId', undefined);
        }} />
      </Form.Item>}</Form.Item>
      <SelectField name="clientId" label="客户" options={clientOptions} required />
      <SelectField name="ownerId" label="责任人" options={byName(canManage(scope) ? members.items : [scope.session.user])} required disabled={!canManage(scope)} />
      <SelectField name="approvalId" label="关联审批" options={[{ value: '', label: '未关联' }, ...approvalOptions]} disabled={!projectId} />
      <MoneyField name="amount" label="合同金额" required />
      <MoneyField name="firstAmount" label="首期金额" />
      <TextField name="firstDate" label="首期计划日期" type="date" />
    </div>
    <TextField name="basis" label="登记依据" multiline required />
  </FormModal>;
}

function SelectProject({ value, onChange, onProject, disabled, items, selected }: {
  value?: string; onChange?: (id?: string) => void; onProject: (id?: string) => void; disabled?: boolean; items: Project[]; selected?: Project;
}) {
  return <Select allowClear showSearch optionFilterProp="label" placeholder="选择项目" disabled={disabled} value={value} options={byName(selected ? [selected] : items)}
    onChange={id => { onChange?.(id); onProject(id); }} />;
}

export function MoneyField({ name, label, required }: { name: string; label: string; required?: boolean }) {
  return <Form.Item name={name} label={label} rules={required ? [{ required: true, message: '请填写' + label }] : undefined}>
    <InputNumber className="full-width" stringMode precision={2} min="0" prefix="¥" />
  </Form.Item>;
}

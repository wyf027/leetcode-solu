'use client';

import { useMemo, useState } from 'react';
import { Alert, Button, Card, Checkbox, Dropdown, Form, Input, Modal, Segmented, Select, Space, Switch, Table, Tabs, Tag } from 'antd';
import { ApartmentOutlined, ArrowDownOutlined, ArrowUpOutlined, DeleteOutlined, FileTextOutlined, HolderOutlined, PlusOutlined, ProfileOutlined } from '@ant-design/icons';
import { Background, BaseEdge, Controls, EdgeLabelRenderer, Handle, Position, ReactFlow, getSmoothStepPath, type Edge, type EdgeProps, type Node, type NodeProps } from '@xyflow/react';
import { api, useList } from '../lib/api';
import { categories, fieldTypeName, newId, operatorName, type Clause, type Flow, type Member, type Operator, type WorkflowNode } from '../lib/model';
import { buildDiagram, insertNode, moveField, replaceNode, type NodePath } from '../lib/workflow';
import { ActionLink, ApplicationField, Crumb, DataState, FormModal, Heading, Search, searchMatch, SelectField, TextField, useAction, type Scope } from './common';

const flowId = (id: string) => encodeURIComponent(id);
const emptyDraft: Flow = {
  id: '', key: '', name: '', category: categories[0], description: '', enabled: false, public: false,
  version: 0, preset: false, fields: [{ id: 'title', label: '申请标题', type: 'text', required: true }], nodes: []
};

function countNodes(nodes: WorkflowNode[]): number {
  return nodes.reduce((total, node) => total + 1 + (node.type === 'condition' ? countNodes(node.yes) + countNodes(node.no) : 0), 0);
}

export function Flows({ scope, id, template }: { scope: Scope; id?: string; template?: string }) {
  const records = useList<Flow>(scope.path('/flows'));
  if (!id || id === 'templates') return <FlowList scope={scope} records={records} catalog={id === 'templates'} />;
  if (records.loading || records.error) return <DataState loading={records.loading} error={records.error} />;
  const original = records.items.find(item => item.id === id);
  const preset = template ? records.items.find(item => item.id === template && item.preset) : undefined;
  if (id !== 'new' && !original) return <><Crumb href="flows" name="流程管理" current="流程配置" /><Alert type="warning" showIcon message="当前客户下没有这条流程" /></>;
  const source = original ?? (preset ? { ...emptyDraft, name: preset.name, category: preset.category, description: preset.description, fields: preset.fields, nodes: preset.nodes } : emptyDraft);
  return <FlowEditor key={id + ':' + (template ?? '')} scope={scope} source={source} templateId={preset?.id} reload={records.refresh} />;
}

function FlowList({ scope, records, catalog }: { scope: Scope; records: ReturnType<typeof useList<Flow>>; catalog: boolean }) {
  const [category, setCategory] = useState('全部');
  const [query, setQuery] = useState('');
  const [status, setStatus] = useState('all');
  const [choosing, setChoosing] = useState(false);
  const action = useAction();
  const choices = records.items.filter(item => item.preset);
  const matches = records.items.filter(item => (!catalog || item.preset) && searchMatch(query, item.name, item.category, item.description)
    && (status === 'all' || item.enabled === (status === 'enabled')));
  const items = matches.filter(item => category === '全部' || item.category === category);
  return <div className="stack">
    {catalog && <Crumb href="flows" name="流程管理" current="流程模板管理" />}
    <Heading title={catalog ? '流程模板管理' : '流程管理'} action={<Space wrap>
      {!catalog && <Button href="#flows/templates">流程模板管理</Button>}
      <Button type="primary" icon={<PlusOutlined />} onClick={() => setChoosing(true)}>新建流程</Button>
    </Space>} />
    <Card>
      <div className="filters"><Search value={query} onChange={setQuery} placeholder="搜索名称、分类或说明" />
        <Select aria-label="启用状态" value={status} onChange={setStatus} options={[
          { value: 'all', label: '全部状态' }, { value: 'enabled', label: '已启用' }, { value: 'disabled', label: '未启用' }
        ]} />
      </div>
      <Segmented className="category-filter" value={category} onChange={setCategory} options={['全部', ...categories].map(name => ({
        value: name, label: name + ' ' + (name === '全部' ? matches.length : matches.filter(item => item.category === name).length)
      }))} />
      <DataState loading={records.loading} error={records.error}>
        <Table rowKey="id" scroll={{ x: 760 }} dataSource={items} locale={{ emptyText: '暂无匹配流程' }} columns={[
          { title: '流程名称', render: (_, item) => <div><ActionLink to={'flows/' + flowId(item.id)}>{item.name}</ActionLink>{item.preset && <Tag bordered={false} className="after-label">预置</Tag>}<div className="muted">{item.description}</div></div> },
          { title: '分类', dataIndex: 'category' }, { title: '字段数', render: (_, item) => item.fields?.length ?? 0 },
          { title: '节点数', render: (_, item) => countNodes(item.nodes ?? []) },
          { title: '版本', render: (_, item) => item.version ? 'V' + item.version : '草稿' },
          { title: '启用', render: (_, item) => <Switch size="small" checked={item.enabled} loading={action.busy} aria-label={item.name + '启用状态'}
            onChange={enabled => action.run(() => api(scope.path('/flows/' + flowId(item.id)), 'PATCH', { enabled }), records.refresh)} /> },
          { title: '向员工开放', render: (_, item) => <Switch size="small" checked={item.public} loading={action.busy} aria-label={item.name + '开放状态'}
            onChange={open => action.run(() => api(scope.path('/flows/' + flowId(item.id)), 'PATCH', { public: open }), records.refresh)} /> },
          { title: '操作', render: (_, item) => <ActionLink to={'flows/' + flowId(item.id)}>配置</ActionLink> }
        ]} />
      </DataState>
    </Card>
    <Modal open={choosing} title="新建流程模板" width={715} onCancel={() => setChoosing(false)} footer={null} destroyOnHidden
      closeIcon={<span aria-label="关闭">×</span>}>
      <div className="template-actions"><Button type="link" onClick={() => { setChoosing(false); scope.navigate('flows/templates'); }}>流程模板管理</Button></div>
      {categories.map(name => <div className="template-group" key={name}><h3>{name}</h3>
        <div className="templates">{choices.filter(item => item.category === name).map(item => <Button key={item.id} href={'#flows/' + flowId(item.id)}
          onClick={() => setChoosing(false)}>{item.name}</Button>)}</div>
      </div>)}
      <div className="template-group"><Button icon={<PlusOutlined />} href="#flows/new" onClick={() => setChoosing(false)}>自定义流程</Button></div>
    </Modal>
  </div>;
}

type DiagramNode = Node<{
  label: string; subtitle?: string; fields?: Clause[]; kind: ReturnType<typeof buildDiagram>['points'][number]['kind'];
  edit?: () => void; inactive?: boolean;
}>;
type DiagramEdge = Edge<{ add: (type: WorkflowNode['type']) => void }>;

function FlowNode({ data }: NodeProps<DiagramNode>) {
  return <div className={'flow-node flow-' + data.kind}>
    {data.kind !== 'start' && <Handle type="target" position={Position.Top} isConnectable={false} />}
    {data.kind === 'join' ? <span className="join-dot" /> : data.edit ? <button className="flow-card nodrag nopan" type="button" onClick={data.edit}>
      <strong>{data.kind === 'start' ? <ProfileOutlined /> : <ApartmentOutlined />} {data.label}</strong>
      {data.fields?.map(field => <small key={field.id}>{field.label}{field.required && <span className="required-mark"> *</span>}</small>)}
      {data.subtitle && <small>{data.subtitle}</small>}{data.inactive && <Tag bordered={false} color="red">账号已停用</Tag>}
      {data.kind === 'start' && !data.fields?.length && <small>点击配置申请表单</small>}
    </button> : <span className="flow-plain">{data.label}</span>}
    {data.kind !== 'end' && <Handle type="source" position={Position.Bottom} isConnectable={false} />}
  </div>;
}

function InsertEdge({ id, data, sourceX, sourceY, targetX, targetY, sourcePosition, targetPosition }: EdgeProps<DiagramEdge>) {
  const [path, labelX, labelY] = getSmoothStepPath({ sourceX, sourceY, targetX, targetY, sourcePosition, targetPosition, borderRadius: 10 });
  return <>
    <BaseEdge id={id} path={path} style={{ stroke: '#c5c5cd', strokeWidth: 1.5 }} />
    {data && <EdgeLabelRenderer>
      <div className="nodrag nopan edge-add" style={{ transform: 'translate(-50%, -50%) translate(' + labelX + 'px, ' + labelY + 'px)' }}>
        <Dropdown trigger={['click']} menu={{ items: [{ key: 'approval', label: '添加审批节点' }, { key: 'condition', label: '添加条件节点' }],
          onClick: ({ key }) => data.add(key as WorkflowNode['type']) }}>
          <button type="button" title="添加节点" aria-label="添加节点"><PlusOutlined /></button>
        </Dropdown>
      </div>
    </EdgeLabelRenderer>}
  </>;
}

const nodeTypes = { workflow: FlowNode };
const edgeTypes = { workflow: InsertEdge };
type EditNode = { node: WorkflowNode; path: NodePath; index?: number };
const fieldTypes = Object.entries(fieldTypeName).map(([value, label]) => ({ value, label }));
const operators = Object.entries(operatorName).map(([value, label]) => ({ value, label }));

function FlowEditor({ scope, source, templateId, reload }: { scope: Scope; source: Flow; templateId?: string; reload: () => void }) {
  const [draft, setDraft] = useState(source);
  const [tab, setTab] = useState('basic');
  const [fieldEditor, setFieldEditor] = useState(false);
  const [formPreview, setFormPreview] = useState(false);
  const [editNode, setEditNode] = useState<EditNode>();
  const memberList = useList<Member>(scope.path('/members?includeInactive=true'));
  const action = useAction();
  const diagram = useMemo(() => buildDiagram(draft.nodes, Math.max(0, draft.fields.length - 2) * 21), [draft.nodes, draft.fields.length]);
  const addNode = (path: NodePath, index: number, type: WorkflowNode['type']) => {
    const id = newId();
    const node: WorkflowNode = type === 'approval'
      ? { id, type, label: '审批', approverId: '' }
      : { id, type, label: '条件分支', fieldId: '', operator: 'eq', value: '', yes: [], no: [] };
    setEditNode({ node, path, index });
  };
  const nodes: DiagramNode[] = diagram.points.map(point => {
    const approval = point.node?.type === 'approval' ? point.node : undefined;
    const condition = point.node?.type === 'condition' ? point.node : undefined;
    const member = memberList.items.find(item => item.id === approval?.approverId);
    const subtitle = approval ? member?.name ?? (approval.approverId ? '原处理人' : '待指定办理人') : condition
      ? [draft.fields.find(item => item.id === condition.fieldId)?.label, operatorName[condition.operator], condition.value].filter(value => value !== '').join(' ')
      : undefined;
    return {
      id: point.id, type: 'workflow', position: { x: point.x - (point.kind === 'join' ? 5 : 113), y: point.y }, data: {
        label: point.label, kind: point.kind, subtitle, inactive: member?.active === false,
        fields: point.kind === 'start' ? draft.fields : undefined,
        edit: point.kind === 'start' ? () => setFieldEditor(true) : point.node ? () => setEditNode({ node: point.node!, path: point.path }) : undefined
      }
    };
  });
  const edges: DiagramEdge[] = diagram.links.map(edge => ({
    id: edge.id, source: edge.source, target: edge.target, type: 'workflow', data: edge.insertion
      ? { add: type => addNode(edge.insertion!.path, edge.insertion!.index, type) } : undefined
  }));
  const update = (patch: Partial<Flow>) => setDraft(current => ({ ...current, ...patch }));

  function save() {
    action.run(async () => {
      if (!draft.name.trim()) { setTab('basic'); throw new Error('请填写流程名称'); }
      return api<Flow>(scope.path(draft.id ? '/flows/' + flowId(draft.id) : '/flows'), draft.id ? 'PUT' : 'POST', {
        name: draft.name.trim(), category: draft.category, description: draft.description, enabled: draft.enabled, public: draft.public,
        fields: draft.fields, nodes: draft.nodes, ...(draft.id ? { version: draft.version } : { templateId })
      });
    }, saved => {
      setDraft(saved); reload();
      if (!source.id) scope.navigate('flows/' + flowId(saved.id));
    });
  }

  return <div className="stack">
    <Crumb href="flows" name="流程管理" current={draft.name || '新建流程'} />
    <Heading title={draft.name || '新建流程'} detail={draft.version ? '版本 V' + draft.version : undefined} action={<Space wrap>
      <Button icon={<FileTextOutlined />} onClick={() => setFormPreview(true)}>申请表预览</Button>
      <Button type="primary" loading={action.busy} onClick={save}>保存配置</Button>
    </Space>} />
    <Tabs activeKey={tab} onChange={setTab} items={[
      { key: 'basic', label: '基本设置', children: <Card className="flow-settings"><Form layout="vertical">
        <Form.Item label="流程名称" required><Input aria-label="流程名称" value={draft.name} onChange={event => update({ name: event.target.value })} maxLength={100} /></Form.Item>
        <Form.Item label="业务分类" required><Select aria-label="业务分类" value={draft.category} onChange={category => update({ category })} options={categories.map(value => ({ value, label: value }))} /></Form.Item>
        <Form.Item label="流程说明"><Input.TextArea aria-label="流程说明" value={draft.description} onChange={event => update({ description: event.target.value })} rows={4} /></Form.Item>
      </Form></Card> },
      { key: 'design', label: '流程设计', children: <div className="flow-canvas">
        <ReactFlow nodes={nodes} edges={edges} nodeTypes={nodeTypes} edgeTypes={edgeTypes} fitView fitViewOptions={{ padding: .24, maxZoom: 1 }}
          nodesDraggable={false} nodesConnectable={false} elementsSelectable={false} minZoom={.12} maxZoom={1.5} proOptions={{ hideAttribution: true }}>
          <Background gap={19} color="#e1dce0" /><Controls showInteractive={false} />
        </ReactFlow>
      </div> },
      { key: 'advanced', label: '高级设置', children: <Card className="flow-settings">
        <div className="switch-row"><span><strong>启用流程</strong><small>保存已启用的配置后发布可发起的版本</small></span><Switch checked={draft.enabled} aria-label="启用流程" onChange={enabled => update({ enabled })} /></div>
        <div className="switch-row"><span><strong>向员工开放</strong><small>已启用且开放的流程可供员工发起</small></span><Switch checked={draft.public} aria-label="向员工开放" onChange={open => update({ public: open })} /></div>
      </Card> }
    ]} />
    {fieldEditor && <FieldsEditor fields={draft.fields} onClose={() => setFieldEditor(false)} save={fields => update({ fields })} />}
    <Modal open={formPreview} title="申请表预览" footer={<Button onClick={() => setFormPreview(false)}>关闭</Button>} onCancel={() => setFormPreview(false)} destroyOnHidden>
      <Form layout="vertical">{draft.fields.map(field => <ApplicationField key={field.id} field={field} preview />)}</Form>
    </Modal>
    {editNode && <NodeEditor key={editNode.node.id} target={editNode} fields={draft.fields} members={memberList.items} close={() => setEditNode(undefined)}
      onSave={node => update({ nodes: editNode.index === undefined ? replaceNode(draft.nodes, editNode.path, editNode.node.id, node)
        : insertNode(draft.nodes, editNode.path, editNode.index, node) })}
      remove={() => { update({ nodes: replaceNode(draft.nodes, editNode.path, editNode.node.id) }); setEditNode(undefined); }} />}
  </div>;
}

function FieldsEditor({ fields, onClose, save }: { fields: Clause[]; onClose: () => void; save: (fields: Clause[]) => void }) {
  const [draft, setDraft] = useState(fields);
  const [dragging, setDragging] = useState<string>();
  const [drop, setDrop] = useState<string>();
  const [error, setError] = useState('');
  const update = (id: string, patch: Partial<Clause>) => setDraft(current => current.map(item => item.id === id ? { ...item, ...patch } : item));

  function finishDrag(beforeId?: string) {
    if (dragging) setDraft(current => moveField(current, dragging, beforeId));
    setDragging(undefined); setDrop(undefined);
  }

  return <Modal open width={760} title="申请表单字段" onCancel={onClose} okText="确认" cancelText="取消" onOk={() => {
    if (draft.some(field => !field.label.trim())) { setError('请填写每一项字段名称'); return; }
    if (draft.some(field => field.type === 'select' && !field.options?.some(option => option.trim()))) { setError('请填写下拉字段的选项'); return; }
    save(draft.map(field => ({ ...field, label: field.label.trim() }))); onClose();
  }}>
    {error && <Alert className="form-error" type="error" message={error} showIcon />}
    <div className="field-list">{draft.map((field, index) => <div key={field.id} className={'field-row' + (dragging === field.id ? ' dragging' : '') + (drop === field.id ? ' drop' : '')}
      onDragOver={event => { if (dragging) { event.preventDefault(); setDrop(field.id); } }} onDrop={event => { event.preventDefault(); finishDrag(field.id); }}>
      <span draggable className="drag-handle" onDragStart={event => {
        event.dataTransfer.setData('text/plain', field.id); event.dataTransfer.effectAllowed = 'move'; setDragging(field.id);
      }} onDragEnd={() => { setDragging(undefined); setDrop(undefined); }} title="拖动排序"><HolderOutlined /></span>
      <Input aria-label="字段名称" placeholder="字段名称" value={field.label} onChange={event => update(field.id, { label: event.target.value })} />
      <Select aria-label="字段类型" options={fieldTypes} value={field.type} onChange={type => update(field.id, { type })} />
      <Checkbox checked={field.required} onChange={event => update(field.id, { required: event.target.checked })}>必填</Checkbox>
      <Space size={0}><Button type="text" size="small" aria-label="上移字段" icon={<ArrowUpOutlined />} disabled={!index} onClick={() => setDraft(current => moveField(current, field.id, draft[index - 1].id))} />
        <Button type="text" size="small" aria-label="下移字段" icon={<ArrowDownOutlined />} disabled={index === draft.length - 1} onClick={() => setDraft(current => moveField(current, field.id, draft[index + 2]?.id))} />
        <Button type="text" danger aria-label="删除字段" icon={<DeleteOutlined />} onClick={() => setDraft(current => current.filter(item => item.id !== field.id))} /></Space>
      {field.type === 'select' && <Input className="field-options" aria-label="下拉选项" placeholder="输入选项，用逗号分隔" value={field.options?.join(',') ?? ''}
        onChange={event => update(field.id, { options: event.target.value.split(/[,，]/) })} />}
    </div>)}</div>
    {dragging && <div className={'drop-end' + (drop === ':end' ? ' drop' : '')} onDragOver={event => { event.preventDefault(); setDrop(':end'); }} onDrop={event => { event.preventDefault(); finishDrag(); }}>拖到末尾</div>}
    <Button className="section-top" icon={<PlusOutlined />} onClick={() => setDraft(current => [...current, { id: newId(), label: '', type: 'text', required: false }])}>添加字段</Button>
  </Modal>;
}

function NodeEditor({ target, fields, members, close, onSave, remove }: {
  target: EditNode; fields: Clause[]; members: Member[]; close: () => void; onSave: (node: WorkflowNode) => void; remove: () => void;
}) {
  const { node } = target;
  const approval = node.type === 'approval';
  const activeMembers = members.filter(member => member.active || (approval && member.id === node.approverId));
  if (approval && node.approverId && !activeMembers.some(member => member.id === node.approverId)) activeMembers.push({ id: node.approverId, name: '原处理人', username: '', active: false });
  return <FormModal title={approval ? '审批节点' : '条件节点'} close={close} initial={node} submit={async values => {
    if (approval) onSave({ ...node, label: values.label, approverId: values.approverId });
    else {
      const compared = fields.find(item => item.id === values.fieldId);
      const value = compared?.type === 'number' ? Number(values.value) : values.value ?? '';
      onSave({ ...node, label: values.label, fieldId: values.fieldId, operator: values.operator as Operator, value: values.operator === 'empty' ? '' : value });
    }
  }}>
    <TextField name="label" label="节点名称" required />
    {approval ? <SelectField name="approverId" label="办理人" required options={activeMembers.map(member => ({
      value: member.id, label: member.name + (member.active ? '' : ' · 账号已停用')
    }))} /> : <>
      <SelectField name="fieldId" label="判断字段" required options={fields.filter(field => field.type !== 'attachment').map(field => ({ value: field.id, label: field.label }))} />
      <SelectField name="operator" label="运算符" required options={operators} />
      <Form.Item noStyle shouldUpdate>{({ getFieldValue }) => getFieldValue('operator') !== 'empty' && <TextField name="value" label="比较值" required />}</Form.Item>
    </>}
    {target.index === undefined && <Button danger type="text" icon={<DeleteOutlined />} onClick={remove}>删除节点</Button>}
  </FormModal>;
}

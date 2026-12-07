'use client';

import { useState } from 'react';
import { Alert, Button, Card, Checkbox, Descriptions, Form, Input, Modal, Popconfirm, Space, Table, Tabs, Tag, Tooltip } from 'antd';
import { InfoCircleOutlined, PlusOutlined } from '@ant-design/icons';
import { api, useList } from '../lib/api';
import { roleName, type Permission, type Role, type User } from '../lib/model';
import { byName, DataState, FormModal, Heading, Search, searchMatch, SelectField, TextField, useAction, type Scope } from './common';

const userId = (id: string) => encodeURIComponent(id);

export function PersonalSeal({ text }: { text?: string }) {
  return <span className="personal-seal">{text || '—'}</span>;
}

export function Users({ scope }: { scope: Scope }) {
  const users = useList<User>(scope.path('/users'));
  const [query, setQuery] = useState('');
  const [selected, setSelected] = useState<User | 'new'>();
  const [temporary, setTemporary] = useState<{ username: string; password: string }>();
  const action = useAction();
  const hq = scope.session.user.role === 'hq_admin';
  const canEdit = (user: User) => hq || user.role === 'employee' || user.id === scope.session.user.id;
  const chosen = selected === 'new' ? undefined : selected;
  return <div className="stack">
    <Heading title="用户管理" action={<Button type="primary" icon={<PlusOutlined />} onClick={() => setSelected('new')}>新增用户</Button>} />
    <Card>
      <div className="filters"><Search value={query} onChange={setQuery} placeholder="搜索姓名、用户名或手机号" /></div>
      <DataState loading={users.loading} error={users.error}>
        <Table rowKey="id" scroll={{ x: 700 }} dataSource={users.items.filter(user => searchMatch(query, user.name, user.username, user.phone))}
          locale={{ emptyText: '暂无用户' }} columns={[
          { title: '姓名', render: (_, user) => <Button type="link" className="plain-link" onClick={() => setSelected(user)}>{user.name}</Button> },
          { title: '用户名', dataIndex: 'username' }, { title: '手机号', dataIndex: 'phone' },
          { title: '账号角色', render: (_, user) => roleName[user.role] },
          { title: '状态', render: (_, user) => <Tag bordered={false} color={user.active ? 'green' : 'default'}>{user.active ? '在用' : '已停用'}</Tag> },
          { title: '操作', render: (_, user) => <Space>
            <Button type="link" className="plain-link" onClick={() => setSelected(user)}>{canEdit(user) ? '编辑' : '查看'}</Button>
            {canEdit(user) && user.id !== scope.session.user.id && <Popconfirm title={(user.active ? '停用' : '启用') + '账号？'}
              description={user.active ? '该用户将无法登录或办理审批。' : undefined} okText="确认" cancelText="取消" onConfirm={() => action.run(
                () => api(scope.path('/users/' + userId(user.id)), 'PATCH', { active: !user.active }), users.refresh
              )}><Button type="link" className="plain-link" danger={user.active}>{user.active ? '停用' : '启用'}</Button></Popconfirm>}
          </Space> }
        ]} />
      </DataState>
    </Card>
    {chosen && !canEdit(chosen) ? <Modal open title={chosen.name} onCancel={() => setSelected(undefined)} footer={<Button onClick={() => setSelected(undefined)}>关闭</Button>}>
      <Descriptions column={1} items={[
        { key: 'username', label: '用户名', children: chosen.username },
        { key: 'phone', label: '手机号', children: chosen.phone },
        { key: 'role', label: '账号角色', children: roleName[chosen.role] },
        { key: 'seal', label: '个人章', children: <PersonalSeal text={chosen.sealText} /> }
      ]} />
    </Modal> : selected && <FormModal title={chosen ? '编辑用户' : '新增用户'} close={() => setSelected(undefined)} initial={chosen ? {
      name: chosen.name, username: chosen.username, phone: chosen.phone, role: chosen.role, sealText: chosen.sealText
    } : { role: 'employee' }} submit={async values => {
      if (!hq) delete values.role;
      if (values.password === '') delete values.password;
      const result = await api<User & { temporaryPassword?: string }>(scope.path('/users' + (chosen ? '/' + userId(chosen.id) : '')), chosen ? 'PATCH' : 'POST', values);
      users.refresh();
      if (result.temporaryPassword) setTemporary({ username: result.username, password: result.temporaryPassword });
    }}>
      <TextField name="name" label="姓名" required />
      <TextField name="username" label="用户名" required />
      <TextField name="phone" label="手机号" type="tel" required />
      {hq && <SelectField name="role" label="账号角色" options={[
        { value: 'employee', label: '员工' }, { value: 'customer_admin', label: '客户管理员' }
      ]} required />}
      {chosen ? <><TextField name="sealText" label="个人章文字" required />
        <Form.Item noStyle shouldUpdate>{({ getFieldValue }) => <PersonalSeal text={getFieldValue('sealText')} />}</Form.Item>
      </> : <Form.Item name="password" label="临时密码" extra="留空由系统生成临时密码。"><Input.Password autoComplete="new-password" /></Form.Item>}
    </FormModal>}
    {temporary && <Modal open title="临时密码" onCancel={() => setTemporary(undefined)} footer={<Button type="primary" onClick={() => setTemporary(undefined)}>关闭</Button>}>
      <Alert type="success" showIcon message={'已为 ' + temporary.username + ' 创建账号'} />
      <p>请将临时密码交给账号本人。首次登录时需要设置新密码。</p>
      <Input value={temporary.password} readOnly aria-label="临时密码" />
    </Modal>}
  </div>;
}

export function Permissions({ scope }: { scope: Scope }) {
  const [tab, setTab] = useState('roles');
  const [editing, setEditing] = useState<Role | 'new'>();
  const [assigning, setAssigning] = useState<User>();
  const [query, setQuery] = useState('');
  const roles = useList<Role>(scope.path('/roles'));
  const users = useList<User>(scope.path('/users'));
  const catalog = useList<Permission>(scope.path('/permissions'));
  const role = editing === 'new' ? undefined : editing;
  const groups = Array.from(new Set(catalog.items.map(item => item.group)));
  const permissionLabel = (id: string) => catalog.items.find(item => item.id === id)?.name ?? id;

  return <div className="stack">
    <Heading title="权限管理" action={tab === 'roles' && <Button type="primary" icon={<PlusOutlined />} onClick={() => setEditing('new')}>新增角色</Button>} />
    <Card>
      <Tabs activeKey={tab} onChange={setTab} items={[
        { key: 'roles', label: '角色管理', children: <DataState loading={roles.loading} error={roles.error}>
          <Table rowKey="id" scroll={{ x: 500 }} dataSource={roles.items} locale={{ emptyText: '暂无自定义角色' }} columns={[
            { title: '角色名称', dataIndex: 'name' },
            { title: '权限点', render: (_, item) => <Space wrap size={[4, 5]}>{item.permissions.map(id => <Tag key={id} bordered={false}>{permissionLabel(id)}</Tag>)}</Space> },
            { title: '操作', render: (_, item) => <Button type="link" onClick={() => setEditing(item)}>编辑角色</Button> }
          ]} />
        </DataState> },
        { key: 'members', label: '人员授权', children: <>
          <div className="filters"><Search value={query} onChange={setQuery} placeholder="搜索成员姓名或用户名" /></div>
          <DataState loading={users.loading || roles.loading} error={users.error || roles.error}>
            <Table rowKey="id" scroll={{ x: 560 }} dataSource={users.items.filter(user => searchMatch(query, user.name, user.username))} locale={{ emptyText: '暂无成员' }} columns={[
              { title: '姓名', dataIndex: 'name' }, { title: '用户名', dataIndex: 'username' },
              { title: '已分配角色', render: (_, user) => <Space wrap size={[4, 5]}>{(user.roleIds ?? []).map(id => <Tag key={id} bordered={false}>{roles.items.find(item => item.id === id)?.name ?? id}</Tag>)}</Space> },
              { title: '状态', render: (_, user) => <Tag bordered={false} color={user.active ? 'green' : 'default'}>{user.active ? '在用' : '已停用'}</Tag> },
              { title: '操作', render: (_, user) => (scope.session.user.role === 'hq_admin' || user.role === 'employee') && <Button type="link" onClick={() => setAssigning(user)}>分配角色</Button> }
            ]} />
          </DataState>
        </> }
      ]} />
    </Card>
    {editing && <FormModal title={role ? '编辑角色' : '新增角色'} width={650} close={() => setEditing(undefined)} initial={{ name: role?.name, permissions: role?.permissions ?? [] }}
      submit={async values => { await api(scope.path('/roles' + (role ? '/' + userId(role.id) : '')), role ? 'PUT' : 'POST', values); roles.refresh(); }}>
      <TextField name="name" label="角色名称" required />
      <DataState loading={catalog.loading} error={catalog.error}>
        <Form.Item name="permissions" label="权限点">
          <Checkbox.Group className="permission-groups">
            {groups.map(group => <div className="permission-group" key={group}><h3>{group}</h3>
              <div>{catalog.items.filter(item => item.group === group).map(item => <Checkbox key={item.id} value={item.id}>
                {item.name} <Tooltip title={item.description}><InfoCircleOutlined className="muted" /></Tooltip>
              </Checkbox>)}</div>
            </div>)}
          </Checkbox.Group>
        </Form.Item>
      </DataState>
    </FormModal>}
    {assigning && <FormModal title={'分配角色 · ' + assigning.name} initial={{ roleIds: assigning.roleIds ?? [] }} close={() => setAssigning(undefined)}
      submit={async values => { await api(scope.path('/users/' + userId(assigning.id) + '/roles'), 'PUT', { roleIds: values.roleIds ?? [] }); users.refresh(); }}>
      <SelectField name="roleIds" label="角色" multiple options={byName(roles.items)} />
    </FormModal>}
  </div>;
}

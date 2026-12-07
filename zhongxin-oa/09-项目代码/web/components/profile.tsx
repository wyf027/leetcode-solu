'use client';

import { useState } from 'react';
import { Button, Card, Descriptions, Form, Image, Input, Modal, Popconfirm, Space, Tag } from 'antd';
import { ContactsOutlined, IdcardOutlined, InfoCircleOutlined, PlusOutlined, QuestionCircleOutlined, SafetyCertificateOutlined, RightOutlined } from '@ant-design/icons';
import { api, fileUrl, useList, useResource } from '../lib/api';
import { roleName, timeLabel, type Member, type Seal } from '../lib/model';
import { Back, DataState, FileInput, FormModal, Heading, TextField, useAction, type Scope } from './common';
import { PersonalSeal } from './management';

function maskPhone(phone?: string) {
  if (!phone) return '未登记';
  return phone.length > 7 ? phone.slice(0, 3) + '****' + phone.slice(-4) : '****';
}

export function Profile({ scope, section }: { scope: Scope; section?: string }) {
  const user = scope.session.user;
  if (section === 'seals') return <Seals scope={scope} />;
  if (section === 'account') return <div className="stack">
    <Back to="my">返回我的</Back><Heading title="账户信息" />
    <Card><Descriptions column={1} items={[
      { key: 'name', label: '姓名', children: user.name },
      { key: 'username', label: '用户名', children: user.username },
      { key: 'phone', label: '手机号', children: maskPhone(user.phone) },
      { key: 'role', label: '角色', children: roleName[user.role] },
      { key: 'status', label: '账号状态', children: <Tag color={user.active ? 'green' : 'default'} bordered={false}>{user.active ? '在用' : '已停用'}</Tag> }
    ]} /></Card>
  </div>;
  if (section === 'members') return <MemberList scope={scope} />;
  if (section === 'help' || section === 'about') return <div className="stack">
    <Back to="my">返回我的</Back><Heading title={section === 'help' ? '使用帮助' : '关于 OAI'} />
    {section === 'help' ? <Card><div className="prose"><p>在工作台搜索已授权的项目或应用。项目详情中可查看本项目的客户、合同及审批。</p>
      <p>日常的发起、办理和审批提醒可在手机端使用。账号和权限由客户管理员维护。</p>
      <p>个人章在「我的签章」展示，企业章可在同一个入口登记和查看。</p></div></Card>
      : <Card><Descriptions column={1} items={[{ key: 'name', label: '应用', children: '中信 OA' }, { key: 'release', label: '版本', children: '一期常规模式' }]} /></Card>}
  </div>;
  return <div className="stack">
    <Heading title="我的" detail={user.name + ' · ' + roleName[user.role]} />
    <Card className="profile-card">
      <ProfileRow icon={<IdcardOutlined />} title="账户信息" href="my/account" />
      <ProfileRow icon={<ContactsOutlined />} title="客户成员" href="my/members" />
      <ProfileRow icon={<SafetyCertificateOutlined />} title="我的签章" href="my/seals" />
      <ProfileRow icon={<QuestionCircleOutlined />} title="使用帮助" href="my/help" />
      <ProfileRow icon={<InfoCircleOutlined />} title="关于 OAI" href="my/about" />
      <ChangePassword scope={scope} />
    </Card>
  </div>;
}

function ProfileRow({ icon, title, href }: { icon: React.ReactNode; title: string; href: string }) {
  return <a className="profile-row" href={'#' + href}><span className="feature-icon">{icon}</span><strong>{title}</strong><RightOutlined className="profile-chevron" /></a>;
}

function MemberList({ scope }: { scope: Scope }) {
  const members = useList<Member>(scope.path('/members'));
  return <div className="stack">
    <Back to="my">返回我的</Back><Heading title="客户成员" />
    <DataState loading={members.loading} error={members.error} empty={!members.items.length ? '暂无成员' : undefined}>
      <Card>{members.items.map(item => <div className="profile-row" key={item.id}><span className="feature-icon"><IdcardOutlined /></span>
        <div><strong>{item.name}</strong><div className="muted">{item.username}</div></div></div>)}</Card>
    </DataState>
  </div>;
}

function ChangePassword({ scope }: { scope: Scope }) {
  const [open, setOpen] = useState(false);
  return <>
    <button className="profile-row" type="button" onClick={() => setOpen(true)}><span className="feature-icon"><SafetyCertificateOutlined /></span><strong>修改密码</strong><RightOutlined className="profile-chevron" /></button>
    {open && <FormModal title="修改密码" close={() => setOpen(false)} submit={async values => {
      await api('/auth/change-password', 'POST', { password: values.password });
    }}>
      <Form.Item name="password" label="新密码" rules={[{ required: true, message: '请输入新密码' }]}><Input.Password autoComplete="new-password" /></Form.Item>
      <Form.Item name="confirm" label="确认新密码" dependencies={['password']} rules={[{ required: true, message: '请确认新密码' }, ({ getFieldValue }) => ({
        validator: (_, value) => value === getFieldValue('password') ? Promise.resolve() : Promise.reject(new Error('两次输入的新密码不一致'))
      })]}><Input.Password autoComplete="new-password" /></Form.Item>
    </FormModal>}
  </>;
}

function Seals({ scope }: { scope: Scope }) {
  const seals = useResource<{ personal: { text: string }; items: Seal[] }>(scope.path('/seals'));
  const [create, setCreate] = useState(false);
  const [view, setView] = useState<Seal>();
  const action = useAction();
  const file = (id: string) => fileUrl(scope.path('/files'), id);
  return <div className="stack">
    <Back to="my">返回我的</Back><Heading title="我的签章" />
    <DataState loading={seals.loading} error={seals.error}>
      <Card title="个人章"><PersonalSeal text={seals.data?.personal?.text ?? scope.session.user.sealText} /></Card>
      <Card title="企业章" extra={<Button type="primary" icon={<PlusOutlined />} onClick={() => setCreate(true)}>添加企业章</Button>}>
        {seals.data?.items.length ? <div className="seal-grid">{seals.data.items.map(item => <Card key={item.id} size="small">
          <div className="seal-card"><Image className="seal-thumbnail" src={file(item.imageId)} alt={item.name + '签章'} preview={false} />
            <div><h3>{item.name}</h3><div className="muted">{item.creditCode}</div><small>{timeLabel(item.createdAt)}</small>
              <div><Space wrap><Button type="link" className="plain-link" onClick={() => setView(item)}>查看资料</Button>
                <Popconfirm title="删除此企业章登记？" okText="删除" cancelText="取消" okButtonProps={{ danger: true }} onConfirm={() =>
                  action.run(() => api(scope.path('/seals/' + encodeURIComponent(item.id)), 'DELETE'), seals.refresh, '已删除')}>
                  <Button type="link" danger loading={action.busy} className="plain-link">删除</Button>
                </Popconfirm></Space></div>
            </div></div>
        </Card>)}</div> : <DataState empty="暂无企业章登记" />}
      </Card>
    </DataState>
    {create && <FormModal title="添加企业章" close={() => setCreate(false)} label="确认登记" submit={async values => {
      await api(scope.path('/seals'), 'POST', values); seals.refresh();
    }}>
      <TextField name="name" label="企业名称" required />
      <TextField name="creditCode" label="统一社会信用代码" required />
      <Form.Item name="licenseId" label="营业执照" rules={[{ required: true, message: '请上传营业执照' }]}><FileInput path={scope.path('/files')} imageOnly /></Form.Item>
      <Form.Item name="imageId" label="签章图片" rules={[{ required: true, message: '请上传签章图片' }]}><FileInput path={scope.path('/files')} imageOnly /></Form.Item>
    </FormModal>}
    {view && <Modal open title={view.name + ' · 企业章资料'} width={760} onCancel={() => setView(undefined)} footer={<Button onClick={() => setView(undefined)}>关闭</Button>}>
      <p className="form-context">统一社会信用代码 {view.creditCode}</p>
      <Image.PreviewGroup><div className="detail-grid">
        <div><h3>营业执照</h3><Image src={file(view.licenseId)} alt="营业执照" /></div>
        <div><h3>签章图片</h3><Image src={file(view.imageId)} alt="签章图片" /></div>
      </div></Image.PreviewGroup>
    </Modal>}
  </div>;
}

'use client';

import { useState, type ReactNode } from 'react';
import { Alert, App, Breadcrumb, Button, Card, Empty, Form, Input, InputNumber, Modal, Select, Skeleton, Space, Tag } from 'antd';
import { ArrowLeftOutlined, PaperClipOutlined, SearchOutlined, UploadOutlined } from '@ant-design/icons';
import { errorMessage, upload } from '../lib/api';
import type { Clause, Session } from '../lib/model';

export type Scope = {
  session: Session;
  customerId: string;
  permissions: string[];
  path: (resource: string) => string;
  navigate: (route: string) => void;
  reloadProfile: () => Promise<void>;
};

export function Heading({ title, detail, action }: { title: string; detail?: ReactNode; action?: ReactNode }) {
  return <div className="heading"><div><h1>{title}</h1>{detail && <p>{detail}</p>}</div>{action}</div>;
}

export function Back({ to, children = '返回' }: { to: string; children?: ReactNode }) {
  return <Button className="back" type="text" icon={<ArrowLeftOutlined />} href={'#' + to}>{children}</Button>;
}

export function Crumb({ href, name, current }: { href: string; name: string; current: string }) {
  return <Breadcrumb className="page-crumb" items={[{ title: <a href={'#' + href}>{name}</a> }, { title: current }]} />;
}

export function DataState({ loading, error, empty, children }: { loading?: boolean; error?: string; empty?: string; children?: ReactNode }) {
  if (loading) return <Card className="data-state"><Skeleton active paragraph={{ rows: 3 }} /></Card>;
  if (error) return <Alert type="error" showIcon message={error} />;
  if (empty) return <Empty image={Empty.PRESENTED_IMAGE_SIMPLE} description={empty} />;
  return <>{children}</>;
}

export function Search({ value, onChange, placeholder }: { value: string; onChange: (value: string) => void; placeholder: string }) {
  return <Input prefix={<SearchOutlined />} allowClear value={value} onChange={event => onChange(event.target.value)} placeholder={placeholder} aria-label={placeholder} />;
}

export function ActionLink({ to, children }: { to: string; children: ReactNode }) {
  return <a className="action-link" href={'#' + to}>{children}</a>;
}

export function searchMatch(query: string, ...values: unknown[]) {
  return values.map(value => value == null ? '' : String(value)).join(' ').toLocaleLowerCase().includes(query.trim().toLocaleLowerCase());
}

export function Status({ value }: { value?: string }) {
  const labels: Record<string, [string, string]> = {
    pending: ['审批中', 'gold'], approved: ['已通过', 'green'], rejected: ['已驳回', 'red'],
    draft: ['草稿', 'default'], published: ['已发布', 'green'], confirmed: ['已确认', 'green'],
    verified: ['已核实', 'green'], unverified: ['待核实', 'gold']
  };
  const [label, color] = labels[value ?? ''] ?? [value || '未提供', 'default'];
  return <Tag color={color} bordered={false}>{label}</Tag>;
}

export function useAction() {
  const { message } = App.useApp();
  const [busy, setBusy] = useState(false);

  async function run<T>(action: () => Promise<T>, onSuccess?: (value: T) => void, success = '已保存') {
    setBusy(true);
    try {
      const value = await action();
      onSuccess?.(value);
      if (success) message.success(success);
      return value;
    } catch (error) {
      message.error(errorMessage(error));
    } finally {
      setBusy(false);
    }
  }

  return { busy, run };
}

export function FormModal({ title, close, submit, initial, children, label = '保存', width }: {
  title: string;
  close: () => void;
  submit: (values: any) => Promise<unknown>;
  initial?: object;
  children: ReactNode;
  label?: string;
  width?: number;
}) {
  const [form] = Form.useForm();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  return <Modal open title={title} width={width} onCancel={close} okText={label} cancelText="取消" confirmLoading={busy}
    maskClosable={!busy} closable={!busy} onOk={() => form.submit()}>
    <Form form={form} layout="vertical" requiredMark initialValues={initial} onFinish={async values => {
      setBusy(true);
      setError('');
      try { await submit(values); close(); }
      catch (failure) { setError(errorMessage(failure)); }
      finally { setBusy(false); }
    }}>
      {error && <Alert className="form-error" type="error" showIcon message={error} />}
      {children}
    </Form>
  </Modal>;
}

export function TextField({ name, label, required, multiline, type, placeholder }: { name: string; label: string; required?: boolean; multiline?: boolean; type?: string; placeholder?: string }) {
  return <Form.Item name={name} label={label} rules={required ? [{ required: true, message: '请填写' + label }] : undefined}>
    {multiline ? <Input.TextArea rows={3} placeholder={placeholder} /> : <Input type={type} placeholder={placeholder} />}
  </Form.Item>;
}

export function SelectField({ name, label, options, required, multiple, disabled }: {
  name: string; label: string; options: { value: string; label: string }[]; required?: boolean; multiple?: boolean; disabled?: boolean;
}) {
  return <Form.Item name={name} label={label} rules={required ? [{ required: true, message: '请选择' + label }] : undefined}>
    <Select options={options} showSearch optionFilterProp="label" mode={multiple ? 'multiple' : undefined} disabled={disabled}
      allowClear={!required} placeholder={'选择' + label} />
  </Form.Item>;
}

export function FileInput({ value, onChange, path, imageOnly, multiple, disabled }: {
  value?: string | string[]; onChange?: (value: string | string[]) => void; path?: string; imageOnly?: boolean; multiple?: boolean; disabled?: boolean;
}) {
  const [names, setNames] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const ids = Array.isArray(value) ? value : value ? [value] : [];
  return <div className="file-input">
    <label className="ant-btn ant-btn-default upload-label" aria-disabled={busy || disabled}>
      <UploadOutlined /> {busy ? '上传中…' : '选择文件'}
      <input type="file" multiple={multiple} accept={imageOnly ? 'image/jpeg,image/png,.jpg,.jpeg,.png' : undefined}
        disabled={busy || disabled || !path} aria-label="选择文件" onChange={async event => {
          const files = Array.from(event.currentTarget.files ?? []);
          event.currentTarget.value = '';
          if (!files.length || !path) return;
          setError('');
          if (imageOnly && files.some(file => !['image/jpeg', 'image/png'].includes(file.type) || file.size > 10 * 1024 * 1024)) {
            setError('请选择不超过 10 MB 的 JPG 或 PNG 图片');
            return;
          }
          setBusy(true);
          const uploaded: string[] = [];
          try {
            for (const file of files) {
              const attachment = await upload(path, file);
              uploaded.push(attachment.id);
              setNames(current => ({ ...current, [attachment.id]: attachment.name }));
            }
          } catch (failure) {
            setError(errorMessage(failure));
          } finally {
            if (uploaded.length) onChange?.(multiple ? [...ids, ...uploaded] : uploaded[0]);
            setBusy(false);
          }
        }} />
    </label>
    {ids.length > 0 && <Space wrap>{ids.map(id => <Tag key={id} icon={<PaperClipOutlined />} closable={!disabled}
      onClose={event => { event.preventDefault(); onChange?.(multiple ? ids.filter(item => item !== id) : ''); }}>{names[id] ?? '已上传文件'}</Tag>)}</Space>}
    {error && <span className="field-error" role="alert">{error}</span>}
  </div>;
}

export function ApplicationField({ field, path, preview }: { field: Clause; path?: string; preview?: boolean }) {
  let control: ReactNode;
  switch (field.type) {
    case 'textarea': control = <Input.TextArea rows={3} />; break;
    case 'number': control = <InputNumber className="full-width" />; break;
    case 'money': control = <InputNumber className="full-width" stringMode precision={2} prefix="¥" />; break;
    case 'date': control = <Input type="date" />; break;
    case 'select': control = <Select options={(field.options ?? []).map(value => ({ label: value, value }))} />; break;
    case 'attachment': control = <FileInput multiple path={path} disabled={preview} />; break;
    default: control = <Input />;
  }
  return <Form.Item name={field.id} label={field.label} required={field.required}
    rules={field.required ? [{ required: true, message: '请填写' + field.label }] : undefined}>{control}</Form.Item>;
}

export const byName = (records: { id: string; name: string }[]) => records.map(item => ({ value: item.id, label: item.name }));

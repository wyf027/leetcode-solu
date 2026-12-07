'use client';

import { useState } from 'react';
import { Button, Card, Descriptions, Form, Input, Modal, Space, Statistic, Table, Tabs, Tag } from 'antd';
import { PlusOutlined } from '@ant-design/icons';
import { api, fileUrl, useList, useResource } from '../lib/api';
import { money, timeLabel, type Contract, type PaymentApproval, type Receipt } from '../lib/model';
import { ActionLink, Back, byName, DataState, FileInput, FormModal, Heading, SelectField, TextField, type Scope } from './common';
import { ContractTable, MoneyField } from './business';

type Overview = { contractCount: number; paymentPending: number; receiptPending: number; balance: string | null };
type Invoice = { id: string; number?: string; title?: string; amount?: string; date?: string; status?: string };
type FinanceModal = 'declare' | 'verify' | 'check' | 'confirm' | 'confirmation';
const id = encodeURIComponent;

export function Finance({ scope, initialTab }: { scope: Scope; initialTab?: string }) {
  const tabs = ['overview', 'receivables', 'receipts', 'payments', 'invoices'];
  const active = tabs.includes(initialTab ?? '') ? initialTab! : 'overview';
  const [dialog, setDialog] = useState<FinanceModal>();
  const [receipt, setReceipt] = useState<Receipt>();
  const [payment, setPayment] = useState<PaymentApproval>();
  const writable = scope.session.user.role === 'hq_admin' || scope.permissions.includes('enterprise');
  const canDeclare = writable || scope.permissions.includes('projects');
  const overview = useResource<Overview>(scope.path('/finance/overview'));
  const contracts = useList<Contract>(scope.path('/contracts'));
  const receipts = useList<Receipt>(scope.path('/finance/receipts'));
  const payments = useList<PaymentApproval>(scope.path('/finance/payment-approvals'));
  const invoices = useList<Invoice>(scope.path('/finance/invoices'));
  function refresh() { overview.refresh(); contracts.refresh(); receipts.refresh(); payments.refresh(); }
  function close() { setDialog(undefined); }
  const paymentBack = '?from=' + encodeURIComponent('finance/payments');
  return <div className="stack">
    <Back to="workspace">返回工作台</Back>
    <Heading title="财务资金" />
    <Card>
      <Tabs activeKey={active} onChange={key => scope.navigate('finance/' + key)} items={[
        { key: 'overview', label: '概览', children: <DataState loading={overview.loading} error={overview.error}>
          {overview.data && <div className="metrics-grid">
            <Card><Statistic title="资金余额" value={overview.data.balance == null ? '未核实' : money(overview.data.balance)} /></Card>
            <Card><Statistic title="合同数量" value={overview.data.contractCount} /></Card>
            <Card><Statistic title="回款待核实" value={overview.data.receiptPending} /></Card>
            <Card><Statistic title="付款待确认" value={overview.data.paymentPending} /></Card>
          </div>}
        </DataState> },
        { key: 'receivables', label: '应收', children: <DataState loading={contracts.loading} error={contracts.error}><ContractTable items={contracts.items} from="finance/receivables" /></DataState> },
        { key: 'receipts', label: '回款', children: <>
          <div className="section-bar"><h2>回款记录</h2><Space wrap>{writable && <Button onClick={() => setDialog('check')}>核对首期回款</Button>}
            {canDeclare && <Button type="primary" icon={<PlusOutlined />} onClick={() => setDialog('declare')}>申报回款</Button>}</Space></div>
          <DataState loading={receipts.loading} error={receipts.error}>
            <Table rowKey="id" scroll={{ x: 660 }} dataSource={receipts.items} locale={{ emptyText: '暂无回款记录' }} columns={[
              { title: '合同', render: (_, item) => <ActionLink to={'contracts/' + id(item.contractId) + '?from=' + id('finance/receipts')}>{item.contractName || '查看合同'}</ActionLink> },
              { title: '金额', render: (_, item) => money(item.amount) }, { title: '到账日期', dataIndex: 'date' },
              { title: '回款依据', dataIndex: 'evidence' },
              { title: '状态', render: (_, item) => <Tag bordered={false} color={item.verified || item.status === 'verified' ? 'green' : 'gold'}>{item.verified || item.status === 'verified' ? '已核实' : '待核实'}</Tag> },
              ...(writable ? [{ title: '操作', render: (_: unknown, item: Receipt) => !item.verified && item.status !== 'verified' && <Button type="link" onClick={() => { setReceipt(item); setDialog('verify'); }}>核实凭据</Button> }] : [])
            ]} />
          </DataState>
        </> },
        { key: 'payments', label: '付款确认', children: <DataState loading={payments.loading} error={payments.error}>
          <Table rowKey="id" scroll={{ x: 670 }} dataSource={payments.items} locale={{ emptyText: '暂无已通过的付款审批' }} columns={[
            { title: '审批单号', render: (_, item) => <ActionLink to={'approval/' + id(item.id) + paymentBack}>{item.number}</ActionLink> },
            { title: '收款方', dataIndex: 'payee' }, { title: '事由', dataIndex: 'title' }, { title: '审批金额', render: (_, item) => money(item.amount) },
            { title: '状态', render: (_, item) => <Tag bordered={false} color={item.confirmation ? 'green' : 'gold'}>{item.confirmation ? '已确认' : '待确认'}</Tag> },
            { title: '操作', render: (_, item) => item.confirmation ? <Button type="link" onClick={() => { setPayment(item); setDialog('confirmation'); }}>查看确认记录</Button>
              : (item.canConfirm ?? writable) && <Button type="link" onClick={() => { setPayment(item); setDialog('confirm'); }}>登记已付</Button> }
          ]} />
        </DataState> },
        { key: 'invoices', label: '发票', children: <DataState loading={invoices.loading} error={invoices.error}>
          <Table rowKey="id" scroll={{ x: 580 }} dataSource={invoices.items} locale={{ emptyText: '暂无发票记录' }} columns={[
            { title: '发票编号', dataIndex: 'number' }, { title: '发票抬头', dataIndex: 'title' },
            { title: '金额', render: (_, item) => money(item.amount) }, { title: '开票日期', dataIndex: 'date' }, { title: '状态', dataIndex: 'status' }
          ]} />
        </DataState> }
      ]} />
    </Card>
    {dialog === 'declare' && <FormModal title="申报回款" close={close} submit={async values => {
      await api(scope.path('/finance/receipts'), 'POST', values); refresh();
    }}>
      <SelectField name="contractId" label="合同" options={byName(contracts.items)} required />
      <MoneyField name="amount" label="回款金额" required />
      <TextField name="date" label="到账日期" type="date" required />
      <TextField name="evidence" label="回款依据" multiline required />
    </FormModal>}
    {dialog === 'verify' && receipt && <FormModal title="核实回款凭据" close={close} submit={async values => {
      await api(scope.path('/finance/receipts/' + id(receipt.id) + '/verify'), 'POST', values); refresh();
    }}>
      <p className="muted form-context">{receipt.contractName} · {money(receipt.amount)} · {receipt.date}</p>
      <p className="form-context">{receipt.evidence}</p>
      <TextField name="evidence" label="核实依据" multiline required />
    </FormModal>}
    {dialog === 'check' && <FormModal title="核对首期回款" close={close} submit={async values => {
      await api(scope.path('/contracts/' + id(values.contractId) + '/collection-check'), 'POST', { date: values.date, evidence: values.evidence }); refresh();
    }}>
      <SelectField name="contractId" label="合同" options={byName(contracts.items)} required />
      <TextField name="date" label="核对截至日期" type="date" required />
      <TextField name="evidence" label="核对依据" multiline required />
    </FormModal>}
    {dialog === 'confirm' && payment && <FormModal title="登记已付" close={close} label="确认付款" initial={{ amount: payment.amount }} submit={async values => {
      const result = await api<PaymentApproval>(scope.path('/finance/payment-approvals/' + id(payment.id) + '/confirmation'), 'POST', { ...values, receiptIds: values.receiptIds ?? [] });
      refresh();
      setPayment(result);
    }}>
      <p className="muted form-context">{payment.number} · {payment.payee} · 审批金额 {money(payment.amount)}</p>
      <MoneyField name="amount" label="实际付款总额" required />
      <TextField name="paidDate" label="最后一笔付款日期" type="date" required />
      <Form.Item name="reference" label="流水号" dependencies={['receiptIds']} rules={[({ getFieldValue }) => ({
        validator: (_, value) => value?.trim() || getFieldValue('receiptIds')?.length ? Promise.resolve() : Promise.reject(new Error('请填写流水号或上传付款回单'))
      })]}><Input /></Form.Item>
      <Form.Item name="receiptIds" label="付款回单"><FileInput path={scope.path('/files')} multiple /></Form.Item>
    </FormModal>}
    {dialog === 'confirmation' && payment?.confirmation && <Modal open title="付款确认记录" onCancel={close} footer={<Button onClick={close}>关闭</Button>}>
      <Descriptions column={1} items={[
        { key: 'approval', label: '审批单', children: <ActionLink to={'approval/' + id(payment.id) + paymentBack}>{payment.number}</ActionLink> },
        { key: 'amount', label: '实付总额', children: money(payment.confirmation.amount) },
        { key: 'date', label: '付款日期', children: payment.confirmation.paidDate },
        { key: 'reference', label: '流水号', children: payment.confirmation.reference || '—' },
        { key: 'receipt', label: '付款回单', children: <Space wrap>{payment.confirmation.receiptIds?.map((item, index) => <a key={item} href={fileUrl(scope.path('/files'), item)} target="_blank" rel="noreferrer">{'回单 ' + (index + 1)}</a>)}</Space> },
        { key: 'who', label: '确认人', children: payment.confirmation.confirmedBy },
        { key: 'time', label: '确认时间', children: timeLabel(payment.confirmation.confirmedAt) }
      ]} />
    </Modal>}
  </div>;
}

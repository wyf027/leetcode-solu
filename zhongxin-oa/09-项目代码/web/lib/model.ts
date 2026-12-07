export type Customer = { id: string; name: string };
export type Member = { id: string; username: string; name: string; active: boolean; projectEligible?: boolean };
export type User = Member & {
  phone: string;
  customerId: string | null;
  role: 'hq_admin' | 'customer_admin' | 'employee';
  sealText: string;
  mustChangePassword: boolean;
  roleIds?: string[];
};
export type Session = {
  user: User;
  customers: Customer[];
  permissions: string[];
  permissionsByCustomer: Record<string, string[]>;
};
export type DemoAccount = { username: string; name: string; customerId: string | null; customerName?: string; role: User['role'] };
export type Permission = { id: string; name: string; group: string; description: string };
export type Role = { id: string; name: string; permissions: string[] };
export type Clause = {
  id: string; label: string; type: 'text' | 'textarea' | 'number' | 'money' | 'date' | 'select' | 'attachment';
  required: boolean; options?: string[];
};
export type ApprovalNode = { id: string; type: 'approval'; label: string; approverId: string };
export type Operator = 'eq' | 'ne' | 'gt' | 'gte' | 'lt' | 'lte' | 'empty';
export type ConditionNode = { id: string; type: 'condition'; label: string; fieldId: string; operator: Operator; value: string | number; yes: WorkflowNode[]; no: WorkflowNode[] };
export type WorkflowNode = ApprovalNode | ConditionNode;
export type Flow = { id: string; key: string; name: string; category: string; description: string; enabled: boolean; public: boolean; version: number; preset: boolean; fields: Clause[]; nodes: WorkflowNode[] };
export type History = { at?: string; by?: string; action?: string; comment?: string };
export type Followup = { id?: string; at?: string; by?: string; result: string; next: string; nextDate?: string; projectId?: string };
export type Client = { id: string; name: string; ownerId: string; ownerName?: string; basis: string; contact?: string; latestFollowup?: Followup | string; followups?: Followup[] };
export type Progress = { id?: string; stage: string; summary: string; risk?: string; closed: boolean; at?: string; by?: string };
export type Project = { id: string; number?: string; name: string; ownerId: string; ownerName?: string; clientIds: string[]; stage: string; summary: string; risk?: string; closed: boolean; progress?: Progress[] };
export type Contract = {
  id: string; number: string; name: string; ownerId: string; ownerName?: string; clientId: string; clientName?: string;
  projectId?: string; approvalId?: string; amount: string; firstAmount?: string; firstDate?: string; basis?: string;
  approvalStatus?: string; receiptStatus?: string; risk?: string; next?: string; history?: History[];
  unpaid?: string; firstUnpaid?: string; firstUnpaidAmount?: string; collectionCheck?: { date: string; evidence: string };
};
export type Approval = {
  id: string; number: string; title: string; flowId: string; flowKey: string; flowName: string; status: string;
  applicantId: string; applicantName: string; projectId?: string; createdAt: string; round: number;
  currentApproverName?: string; currentStepId?: string; attachments?: { id: string; name: string }[]; version?: number; values: Record<string, unknown>; fields: Clause[]; nodes: WorkflowNode[];
  steps: { id: string; label: string; approverId: string; approverName: string; active: boolean; status: string; approverActive?: boolean; accountActive?: boolean }[];
  history: History[]; canDecide: boolean; canRemind?: boolean;
};
export type Notification = { id: string; title: string; body: string; approvalId?: string; read: boolean; createdAt: string };
export type Receipt = { id: string; contractId: string; contractName?: string; amount: string; date: string; evidence: string; verified?: boolean; status?: string };
export type PaymentConfirmation = { amount: string; paidDate: string; reference?: string; receiptIds?: string[]; confirmedBy?: string; confirmedAt?: string };
export type PaymentApproval = { id: string; number: string; title: string; payee: string; amount: string; status: string; canConfirm?: boolean; confirmation?: PaymentConfirmation };
export type Schedule = { id: string; title: string; date: string; time: string; timezone: string; note?: string; projectId?: string };
export type Contact = { id: string; name: string; phone: string; note?: string };
export type Knowledge = { id: string; title: string; body: string; status: string };
export type Report = Knowledge & { recipientId?: string };
export type Seal = { id: string; name: string; creditCode: string; licenseId: string; imageId: string; createdAt: string };

export const roleName = { hq_admin: '总部管理员', customer_admin: '客户管理员', employee: '员工' };
export const categories = ['日常业务', '人事', '公司治理与经营'];
export const fieldTypeName: Record<Clause['type'], string> = {
  text: '单行文本', textarea: '多行文本', number: '数字', money: '金额', date: '日期', select: '下拉选项', attachment: '附件'
};
export const operatorName: Record<Operator, string> = {
  eq: '等于', ne: '不等于', gt: '大于', gte: '大于或等于', lt: '小于', lte: '小于或等于', empty: '为空'
};

export function money(value?: string | number | null) {
  if (value === '' || value === null || value === undefined) return '未提供';
  const amount = Number(value);
  return Number.isFinite(amount) ? '¥' + amount.toLocaleString('zh-CN', { minimumFractionDigits: 2, maximumFractionDigits: 2 }) : String(value);
}

export function timeLabel(value?: string) {
  if (!value) return '日期未记录';
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? value : date.toLocaleString('zh-CN', { hour12: false });
}

export function newId() {
  const bytes = crypto.getRandomValues(new Uint8Array(16));
  bytes[6] = (bytes[6] & 15) | 64;
  bytes[8] = (bytes[8] & 63) | 128;
  const hex = Array.from(bytes, byte => byte.toString(16).padStart(2, '0')).join('');
  return [hex.slice(0, 8), hex.slice(8, 12), hex.slice(12, 16), hex.slice(16, 20), hex.slice(20)].join('-');
}

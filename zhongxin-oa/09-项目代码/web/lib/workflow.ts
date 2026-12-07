import type { Clause, WorkflowNode } from './model';

type Branch = { id: string; branch: 'yes' | 'no' };
export type NodePath = Branch[];

function editList(nodes: WorkflowNode[], parents: NodePath, edit: (nodes: WorkflowNode[]) => WorkflowNode[]): WorkflowNode[] {
  const [parent, ...rest] = parents;
  if (!parent) return edit(nodes);
  return nodes.map(node => node.type === 'condition' && node.id === parent.id
    ? { ...node, [parent.branch]: editList(node[parent.branch], rest, edit) }
    : node);
}

export function insertNode(nodes: WorkflowNode[], path: NodePath, index: number, node: WorkflowNode) {
  return editList(nodes, path, list => [...list.slice(0, index), node, ...list.slice(index)]);
}

export function replaceNode(nodes: WorkflowNode[], path: NodePath, id: string, node?: WorkflowNode) {
  return editList(nodes, path, list => list.flatMap(item => item.id === id ? node ? [node] : [] : [item]));
}

export function moveField<T extends Pick<Clause, 'id'>>(fields: T[], movingId: string, beforeId?: string) {
  const moving = fields.find(field => field.id === movingId);
  if (!moving || movingId === beforeId) return fields;
  const rest = fields.filter(field => field.id !== movingId);
  const index = beforeId ? rest.findIndex(field => field.id === beforeId) : rest.length;
  return index < 0 ? fields : [...rest.slice(0, index), moving, ...rest.slice(index)];
}

type Point = {
  id: string;
  x: number;
  y: number;
  kind: 'start' | 'end' | 'branch' | 'join' | WorkflowNode['type'];
  label: string;
  path: NodePath;
  node?: WorkflowNode;
};
type Link = { id: string; source: string; target: string; insertion?: { path: NodePath; index: number } };

const horizontalGap = 70;
const cardWidth = 226;
const rowHeight = 145;

function measure(nodes: WorkflowNode[]): number {
  return Math.max(cardWidth, ...nodes.flatMap(node =>
    node.type === 'condition' ? [measure(node.yes) + measure(node.no) + horizontalGap] : []));
}

export function buildDiagram(nodes: WorkflowNode[], extraStartHeight = 0) {
  const points: Point[] = [{ id: ':start', x: 0, y: 0, kind: 'start', label: '提交申请', path: [] }];
  const links: Link[] = [];

  function link(source: string, target: string, insertion?: Link['insertion']) {
    links.push({ id: source + '→' + target, source, target, insertion });
  }

  function walk(list: WorkflowNode[], path: NodePath, x: number, initialY: number, initialSource: string) {
    let y = initialY;
    let source = initialSource;
    list.forEach((node, index) => {
      points.push({ id: node.id, x, y, kind: node.type, label: node.label, path, node });
      link(source, node.id, { path, index });
      source = node.id;
      y += rowHeight;
      if (node.type !== 'condition') return;

      const yesWidth = measure(node.yes);
      const noWidth = measure(node.no);
      const yesX = x - (noWidth + horizontalGap) / 2;
      const noX = x + (yesWidth + horizontalGap) / 2;
      const yesId = node.id + ':yes';
      const noId = node.id + ':no';
      const yesPath = [...path, { id: node.id, branch: 'yes' as const }];
      const noPath = [...path, { id: node.id, branch: 'no' as const }];
      points.push(
        { id: yesId, x: yesX, y, kind: 'branch', label: '满足条件', path: yesPath },
        { id: noId, x: noX, y, kind: 'branch', label: '默认分支', path: noPath }
      );
      link(node.id, yesId);
      link(node.id, noId);
      const yes = walk(node.yes, yesPath, yesX, y + rowHeight - 24, yesId);
      const no = walk(node.no, noPath, noX, y + rowHeight - 24, noId);
      const join = node.id + ':join';
      y = Math.max(yes.y, no.y);
      points.push({ id: join, x, y, kind: 'join', label: '', path });
      link(yes.source, join, { path: yesPath, index: node.yes.length });
      link(no.source, join, { path: noPath, index: node.no.length });
      source = join;
      y += rowHeight - 55;
    });
    return { source, y };
  }

  const end = walk(nodes, [], 0, rowHeight + extraStartHeight, ':start');
  points.push({ id: ':end', x: 0, y: end.y, kind: 'end', label: '结束', path: [] });
  link(end.source, ':end', { path: [], index: nodes.length });
  return { points, links };
}

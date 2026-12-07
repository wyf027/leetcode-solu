import assert from 'node:assert/strict';
import { test } from 'node:test';

import { buildDiagram, insertNode, moveField } from '../lib/workflow.ts';

const reviewer = { id: 'review', label: '经理审批', type: 'approval', approverId: 'member-1' };
const final = { ...reviewer, id: 'final', label: '会签' };
const gate = {
  id: 'condition', label: '金额分流', type: 'condition', fieldId: 'amount',
  operator: 'gt', value: 1000, yes: [], no: []
};

test('inserting a branch node preserves the sibling branch and original revision', () => {
  const changed = insertNode([gate, final], [{ id: gate.id, branch: 'yes' }], 0, reviewer);
  assert.deepEqual(changed[0].yes, [reviewer]);
  assert.deepEqual(changed[0].no, []);
  assert.deepEqual(gate.yes, []);
  assert.equal(changed[1], final);
});

test('both branch paths join before the next public approval', () => {
  const { links } = buildDiagram([{ ...gate, yes: [reviewer] }, final]);
  const incomingFinal = links.find(edge => edge.target === final.id);
  const incomingJoin = links.filter(edge => edge.target === incomingFinal.source);
  assert.deepEqual(incomingJoin.map(edge => edge.source).sort(), ['condition:no', reviewer.id]);
});

test('dragging a field before another keeps all unaffected fields ordered', () => {
  const fields = ['title', 'amount', 'attachment', 'note'].map(id => ({ id }));
  assert.deepEqual(moveField(fields, 'attachment', 'amount').map(({ id }) => id), ['title', 'attachment', 'amount', 'note']);
  assert.deepEqual(fields.map(({ id }) => id), ['title', 'amount', 'attachment', 'note']);
});

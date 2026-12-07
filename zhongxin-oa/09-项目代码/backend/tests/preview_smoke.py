import base64
import concurrent.futures
import datetime
import json
import sys
import urllib.error
import urllib.request
import uuid

ROOT = sys.argv[1] + '/api/v1'
C = '/customers/beijing'
PNG = base64.b64decode('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+a4r0AAAAASUVORK5CYII=')

def api(path, method='GET', data=None, token=None, status=200, raw=None, content_type=None):
    headers = {}
    body = raw
    if token:
        headers['Authorization'] = 'Bearer ' + token
    if data is not None:
        body = json.dumps(data, ensure_ascii=False).encode()
        content_type = 'application/json'
    if content_type:
        headers['Content-Type'] = content_type
    request = urllib.request.Request(ROOT + path, body, headers, method=method)
    try:
        with urllib.request.urlopen(request, timeout=15) as response:
            result = response.read()
            code = response.status
            json_type = 'json' in response.headers['Content-Type']
    except urllib.error.HTTPError as error:
        result, code, json_type = error.read(), error.code, 'json' in error.headers.get('Content-Type', '')
    assert (code == status if isinstance(status, int) else code in status), (path, code, result[:400])
    return json.loads(result) if json_type and result else result

def login(username):
    result = api('/auth/demo', 'POST', {'username':username})
    assert result['user']['username'] == username
    return result['token'], result['user']['id']

def upload(token, name):
    body = (f'--oai_test\r\nContent-Disposition: form-data; name="file"; filename="{name}"\r\nContent-Type: image/png\r\n\r\n'.encode()
            + PNG + b'\r\n--oai_test--\r\n')
    return api(C+'/files','POST',token=token,raw=body,content_type='multipart/form-data; boundary=oai_test')['id']

def complete(item, tokens):
    for _ in range(9):
        if item['status'] == 'approved':
            return item
        step = next(step for step in item['steps'] if step['status'] == 'pending')
        item = api(C+'/approvals/'+item['id']+'/decision','POST',{'action':'approve','comment':'自动联调','stepId':step['id']},tokens[step['approverId']])
    raise AssertionError('审批未完成')

def fill_defaults(flow, title, docs):
    result = {}
    for field in flow['fields']:
        field_id = field['id']
        if field_id == 'title':
            result[field_id] = title
        elif field_id == 'payee':
            result[field_id] = '联调收款方'
        elif field_id == 'amount':
            result[field_id] = '100.00'
        elif field.get('required'):
            result[field_id] = {'money':'100.00','number':'100','date':'2026-12-07','attachment':docs,
                'select':(field.get('options') or ['其他'])[0]}.get(field['type'], '联调用途')
    return result

def expect(condition, message):
    assert condition, message
    print('PASS', message, flush=True)

assert api('/health')['ok']
api('/me',status=401)
lin, lin_id = login('bj.linyuan')
lu, lu_id = login('bj.lucheng')
zhou, zhou_id = login('bj.zhouning')
hq, hq_id = login('admin')
tokens = {lin_id: lin, lu_id: lu, zhou_id: zhou, hq_id:hq}
for account in api('/auth/demo-accounts')['items']:
    if account['customerId']=='beijing' and account['username'] not in ('bj.linyuan','bj.lucheng','bj.zhouning'):
        token, identity = login(account['username'])
        tokens[identity] = token
api('/customers/shanghai/projects',token=lu,status=(403,404))
api(C+'/users',token=lu,status=(403,404))
expect(len(api(C+'/permissions',token=lin)['items']) == 12, 'authentication, cross-customer isolation and 12 permissions')

suffix = str(uuid.uuid4().int)[-8:]
member = api(C+'/users','POST',{'username':'qa.'+suffix,'name':'联调停用处理人','phone':'199'+suffix,
    'password':'OaiQA-Password!223'},lin)
api(C+'/users/'+member['id'],'PATCH',{'active':False},lin)
public_members = api(C+'/members',token=lin)['items']
editor_members = api(C+'/members?includeInactive=true',token=lin)['items']
api(C+'/members?includeInactive=true',token=lu,status=403)
expect(not any(item['id']==member['id'] for item in public_members)
    and any(item['id']==member['id'] and item['name']=='联调停用处理人' and not item['active'] for item in editor_members),
    'flow editor retains disabled approver names without exposing them through the ordinary members endpoint')

flow_items = api(C+'/flows',token=lin)['items']
expect(sum(bool(flow['preset']) for flow in flow_items)==19,'all 19 presets')
folder = api(C+'/clients','POST',{'name':'自动联调客户','ownerId':lin_id,'basis':'验收'},lin)
project = api(C+'/projects','POST',{'name':'自动联调项目','ownerId':lin_id,'clientIds':[folder['id']]},lin)
api(C+'/projects','POST',{'name':'不可代派项目','ownerId':lin_id,'clientIds':[]},zhou,status=(400,403))
api(C+'/clients/'+folder['id']+'/followups','POST',{'projectId':project['id'],'result':'已走查','next':'复核'},lin)

custom = api(C+'/flows','POST',{'name':'自动联调双分支','category':'日常业务','description':'验证两路汇合','enabled':True,'public':True,
    'fields':[{'id':'title','label':'申请标题','type':'text','required':True},{'id':'amount','label':'金额','type':'money','required':True}],
    'nodes':[{'id':'condition','type':'condition','label':'金额','fieldId':'amount','operator':'gte','value':'50',
        'yes':[{'id':'yes','type':'approval','label':'满足条件','approverId':lu_id}],
        'no':[{'id':'no','type':'approval','label':'默认分支','approverId':lu_id}]},
        {'id':'shared','type':'approval','label':'公共节点','approverId':lu_id}]},lin)
for amount, label in [('60','满足条件'),('40','默认分支')]:
    aid = str(uuid.uuid4())
    data = {'flowId':custom['id'],'version':custom['version'],'title':'审批分支测试','values':{'title':'审批分支测试','amount':amount},'requestId':aid}
    item = api(C+'/approvals','POST',data,zhou)
    same = api(C+'/approvals','POST',data,zhou)
    assert item['id'] == same['id']
    assert [step['label'] for step in item['steps']]==[label,'公共节点']
    first = item['steps'][0]['id']
    path = C+'/approvals/'+item['id']+'/decision'
    def decide():
        return api(path,'POST',{'action':'approve','comment':'并发验收','stepId':first},lu,status=(200,409))
    with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
        responses=list(pool.map(lambda _:decide(), range(2)))
    assert sum('error' not in answer for answer in responses) == 1, responses
    current = api(C+'/approvals/'+item['id'],token=lu)
    assert current['steps'][1]['status']=='pending'
    finished = complete(current,tokens)
    assert finished['status']=='approved'
expect(True,'both condition branches, one shared node, repeated submission and concurrent step decisions')

docs=[upload(lin,'联调附件.png')]
contract_flow = next(x for x in flow_items if x['key']=='contract')
contract_title='关联项目合同审批'
contract_approval = api(C+'/approvals','POST',{'flowId':contract_flow['id'],'version':contract_flow['version'],
    'title':contract_title,'values':fill_defaults(contract_flow,contract_title,docs),'projectId':project['id'],'requestId':str(uuid.uuid4())},lin)
contract = api(C+'/contracts','POST',{'name':'联调合同','ownerId':lin_id,'clientId':folder['id'],'projectId':project['id'],
    'approvalId':contract_approval['id'],'amount':'100.00','firstAmount':'60','firstDate':'2026-12-07','basis':'联调建档'},lin)
today=datetime.date.today().isoformat()
receipt=api(C+'/finance/receipts','POST',{'contractId':contract['id'],'amount':'30','date':today,'evidence':'联调依据'},lin)
api(C+'/finance/receipts/'+receipt['id']+'/verify','POST',{'evidence':'已核对'},lin)
rechecked=api(C+'/contracts/'+contract['id']+'/collection-check','POST',{'date':today,'evidence':'首期已核对'},lin)
expect(rechecked['unpaid']=='30.00','customer follow-up, project approval, contract linkage and receipt verification')

payment_flow=next(x for x in flow_items if x['key']=='payment')
payment_title='联调付款审批'
payment=api(C+'/approvals','POST',{'flowId':payment_flow['id'],'version':payment_flow['version'],'title':payment_title,
   'values':fill_defaults(payment_flow,payment_title,docs),'projectId':project['id'],'requestId':str(uuid.uuid4())},lin)
payment=complete(payment,tokens)
path=C+'/finance/payment-approvals/'+payment['id']+'/confirmation'
api(path,'POST',{'amount':'50','paidDate':today,'reference':'禁止少付'},lin,status=400)
with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
    rows=list(pool.map(lambda i:api(path,'POST',{'amount':'100','paidDate':today,'reference':f'联调流水{i}'},lin),range(2)))
expect(rows[0]['status']=='confirmed' and rows[0]['confirmation']==rows[1]['confirmation'],'payment validation and one idempotent confirmation')

img=upload(lin,'企业章.png')
license_id=upload(lin,'执照.png')
seal=api(C+'/seals','POST',{'name':'联调企业章','creditCode':'QA00000000','licenseId':license_id,'imageId':img},lin)
api(C+'/files/'+img,token=zhou,status=(403,404))
api(C+'/seals/'+seal['id'],'DELETE',token=lin)
expect(not any(x['id']==seal['id'] for x in api(C+'/seals',token=lin)['items']),'seal upload, scoped download and direct deletion')

schedule=api(C+'/schedules','POST',{'title':'近日联调事项','date':'2026-12-01','time':'10:00','timezone':'Asia/Shanghai','note':'测试','projectId':project['id']},lin)
expect(any(x['id']==schedule['id'] for x in api(C+'/schedules',token=lin)['items']),'personal schedule create and read')

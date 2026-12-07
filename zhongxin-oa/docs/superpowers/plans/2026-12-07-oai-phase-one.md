# 中信 OA 一期实现计划

实现范围以[常规模式需求](../specs/2026-12-07-oai-phase-one-requirements-design.md)和[单机架构](../specs/2026-12-07-oai-phase-one-architecture-design.md)为准。

- [x] Rust 身份、权限、文件、流程和审批，验证跨客户、发布版本、条件合流和并发办理。
- [x] Rust 客户、项目、合同、财务、日程、知识与签章，验证关联约束、单笔付款、企业章删除。
- [x] Next.js 管理端用 Ant Design，流程设计用 React Flow，部署前跑类型检查和生产构建。
- [x] Flutter 客户端使用同一 API，验证手机工作台、审批列表、发起、详情、通知和「我的」，构建 Web 预览。
- [x] 在 server20 启动隔离的 PostgreSQL、Rust 和 Next.js，验证 Web 与手机浏览器预览和真实数据库读写。

## 跨端接口约定

API 前缀 /api/v1。客户子路径 C = /api/v1/customers/{customerId}。成功返回 JSON 对象，列表统一 {items:[…]}，错误 {error:"中文提示"}。字符串 ID。时间为 ISO 字符串。Web 公开 API 使用同源会话，Flutter 原生用 Bearer。测试用户均为虚构演示数据。

### 账号和通用

- GET /api/v1/health => {ok:true}。
- POST /api/v1/auth/password {username,password}，POST /api/v1/auth/sms/challenges {phone}，POST /api/v1/auth/sms/verify {phone,code}，POST /api/v1/auth/demo {username}。登录成功响应和 GET /api/v1/me 相同，加 token 字段。POST /api/v1/auth/logout 注销。POST /api/v1/auth/change-password {password}。
- GET /api/v1/auth/demo-accounts => items[{username,name,customerId,role}]。仅预览提供。预览 seeded HQ 用户 admin、客户管理员 bj.linyuan、员工 bj.lucheng 和 bj.zhouning。
- me => {user:{id,username,name,phone,customerId,role,active,sealText,mustChangePassword},customers:[{id,name}],permissions:[key],permissionsByCustomer:{id:[key]}}。角色 hq_admin/customer_admin/employee。
- 权限键 users、flows、enterprise、projects、invited、ledger_phone、ledger_employee_no、knowledge_read、knowledge_write、disclosure_write、disclosure_read、audit_read。
- C/users（GET/POST）、C/users/{id}（PATCH 或 PUT）；POST {username,name,phone,password?,role?}，编辑 {username?,name?,phone?,active?,sealText?,role?}。C/members GET 为普通用户可读的在用成员 {id,name,username,active}，管理员用户表另对有权者提供手机号和角色。
- C/permissions GET => items[{id,name,group,description}]，C/roles GET/POST，C/roles/{id} PATCH/PUT {name,permissions:[key]}，C/users/{id}/roles PUT {roleIds:[id]}。用户列表含 roleIds。
- C/files POST multipart 字段 file，返回 {id,name,url,contentType,size}。C/files/{id} GET 下载，附件仍做账号、客户和业务可读性校验。

### 流程与审批

- C/flows GET => items[{id,key,name,category,description,enabled,public,version,preset,fields,nodes}]。所有预置可列。POST /flows 或 PUT /flows/{id} {name,category,description,enabled,public,fields,nodes,templateId?,version?}。PATCH /flows/{id} {enabled?,public?} 简单切换。启用并配置完成时发布新版本，已提交审批保留定义。category 用日常业务、人事、公司治理与经营。
- fields 元素 {id,label,type,required,options?}，type 是 text/textarea/number/money/date/select/attachment。默认 title 字段用于标题。nodes 是有序原生节点 [{id,type:"approval",label,approverId} 或 {id,type:"condition",label,fieldId,operator,value,yes:[…],no:[…]}]，operator eq/ne/gt/gte/lt/lte/empty。
- C/approvals?view=pending|mine|processed|cc|history&search=…&projectId=… GET => {items,counts?}。C/approvals POST {flowId,version,title,values:{fieldId:value},projectId?,requestId?}。补充附件字段用 file id 数组。
- C/approvals/{id} GET => {id,number,title,flowId,flowKey,flowName,status,applicantId,applicantName,projectId,createdAt,round,values,fields,nodes,steps,history,canDecide,currentApproverName}。status pending/approved/rejected。步骤 {id,label,approverId,approverName,active,status}，历史 {action,by,at,comment}。C/approvals/{id}/decision POST {action:"approve"|"reject",comment}。C/approvals/{id}/remind POST {}。
- C/notifications GET => items[{id,title,body,approvalId,read,createdAt}]。C/notifications/{id}/read POST，C/devices POST {token,platform} 绑定有效设备。

### 客户业务与个人

- C/clients C/projects C/contracts C/schedules C/contacts C/knowledge C/reports 统一 GET/POST 列表与创建，GET/PUT /{id} 详情与编辑，记录返回顶层 id 和字段。items 含授权范围内记录。客户主档来自同一 customers，客户入口以有业务可见范围的真实客户关联为准。
- client {id,name,ownerId,ownerName,basis,contact,latestFollowup,followups:[…]}。POST C/clients/{id}/followups {result,next,nextDate?,projectId?}。
- project {id,name,ownerId,ownerName,clientIds:[id],stage,summary,risk,closed,progress:[…]}。POST C/projects/{id}/progress {stage,summary,risk,closed}。
- contract {id,number,name,ownerId,ownerName,clientId,clientName,projectId,approvalId,amount,firstAmount,firstDate,basis,approvalStatus,receiptStatus,risk,next,history:[{at,by,action}]}。金额传元的十进制字符串。GET C/contracts?search=&filter=approval|receipts。
- GET C/finance/payment-approvals => items[{id,number,title,payee,amount,status,confirmation?}]。POST /payment-approvals/{approvalId}/confirmation {amount,paidDate,reference,receiptIds:[]}。GET/POST C/finance/receipts {contractId,amount,date,evidence}，POST /receipts/{id}/verify {evidence}，POST C/contracts/{id}/collection-check {date,evidence}。GET C/finance/overview 和 GET C/finance/invoices。
- schedule {id,title,date,time,timezone,note,projectId?}。contact {id,name,phone,note}。knowledge {id,title,body,status}、report {id,title,body,recipientId,status}。
- GET C/seals => {personal:{text},items:[{id,name,creditCode,licenseId,imageId,createdAt}]}。POST C/seals {name,creditCode,licenseId,imageId}，DELETE C/seals/{id}。

## 联调验证

- 未登录受保护接口返回 401。客户 A 低权限账号在客户 B 的请求拒绝。
- 有效预置发布后，手机预览发起审批。条件两边独立测试，历史路径不随新版变更。
- 同时使用两个窗口提交同一节点决定和同一付款确认，各保留首条有效记录。
- 使用数据库读取、生产构建和两个实际预览入口验证交付。外部短信或移动推送凭据缺失时保持可配置，并准确说明真机联调状态。

## 预览验收记录

server20 的管理端和 Flutter 手机预览使用同一入口和会话。Rust、Next.js 和预览代理均已启动，数据库为独立 PostgreSQL。

- Chromium 验证了管理端登录、流程弹窗、同页身份切换、合同，以及 Flutter 工作台、审批模板、账户信息和签章入口。
- 隔离 PostgreSQL 验证了 19 个模板、12 个权限点、客户隔离、停用标记、条件汇合、重复审批、合同回款、付款确认和签章删除。
- 真实短信及 iPhone、安卓真机推送的通道凭据与签名留待联调配置。

import type { Metadata } from 'next';
import { AntdRegistry } from '@ant-design/nextjs-registry';
import '@xyflow/react/dist/style.css';
import './styles.css';

export const metadata: Metadata = {
  title: 'OAI 工作台',
  description: '中信 OA 管理端',
  icons: '/oai-app-icon.png'
};

export default function RootLayout({ children }: Readonly<{ children: React.ReactNode }>) {
  return <html lang="zh-CN"><body><AntdRegistry>{children}</AntdRegistry></body></html>;
}

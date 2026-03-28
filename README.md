# weclawbot-api

微信机器人 API 服务，使用 Rust 编写。支持多机器人管理、消息收发、正在输入状态等功能。

## 功能特性

- 二维码扫码登录
- 接收和发送微信消息
- 发送正在输入状态
- 多机器人管理
- RESTful API 服务
- 控制台交互命令

## 快速开始

### 环境要求

- Rust 1.70+
- Cargo

### 编译运行

```bash
# 编译
cargo build --release

# 运行 (默认端口 26322)
cargo run --release

# 指定端口运行
cargo run --release -- --port 8080
```

### 首次使用

程序启动后会提示进行扫码登录。使用微信扫描终端显示的二维码即可完成登录。

## 控制台命令

| 命令 | 说明 |
|------|------|
| `/login` | 扫码添加新的机器人账号 |
| `/bots` | 列出所有已登录的机器人并选择活跃账号 |
| `/bot <num>` | 按编号选择活跃机器人 |
| `/del <num>` | 按编号删除机器人 |
| `<文本>` | 使用当前活跃机器人发送消息 |

## API 接口

API 服务默认监听端口 `26322`。

### 认证方式

所有 API 请求需在请求体中包含 `token` 字段进行认证。API Token 在登录时自动生成，可通过 `/bots` 命令查看。

### 发送消息

**POST** `/messages`

```bash
curl -X POST http://localhost:26322/messages \
  -H "Content-Type: application/json" \
  -d '{
    "bot_id": "your_bot_id@im.bot",
    "text": "你好",
    "token": "your_api_token"
  }'
```

成功响应：

```json
{"code":200,"message":"OK"}
```

失败响应：

```json
{"code":400,"error":"Missing text"}
{"code":401,"error":"Unauthorized"}
{"code":404,"error":"Bot not found"}
{"code":400,"error":"Context not ready"}
```

### 发送正在输入状态

**POST** `/typing`

```bash
curl -X POST http://localhost:26322/typing \
  -H "Content-Type: application/json" \
  -d '{
    "bot_id": "your_bot_id@im.bot",
    "status": 1,
    "token": "your_api_token"
  }'
```

| status | 说明 |
|--------|------|
| 1 | 正在输入 |
| 0 | 停止输入 |

### 参数说明

| 参数 | 类型 | 必填 | 说明 |
|------|------|------|------|
| bot_id | string | 是 | 机器人 ID |
| text | string | 是 | 消息内容 (仅 messages 接口) |
| status | int | 否 | 输入状态，默认 1 (仅 typing 接口) |
| token | string | 是 | API Token，在请求体中传递 |

> **注意**: 发送消息前需要先收到过消息（需要 context_token），否则会返回 "Context not ready" 错误。

## 配置文件

配置文件保存在 `./config/auth.json`，包含所有已登录机器人的信息：

```json
{
  "bots": {
    "bot_id": {
      "bot_token": "xxx",
      "bot_id": "xxx",
      "get_updates_buf": "",
      "ilink_user_id": "xxx",
      "context_token": "xxx",
      "api_token": "xxx"
    }
  }
}
```

## 项目结构

```
src/
├── main.rs      # 程序入口，控制台命令处理
├── api.rs       # HTTP API 服务
├── config.rs    # 配置文件读写
├── models.rs    # 数据模型定义
├── qr_login.rs  # 二维码登录流程
└── weixin.rs    # 微信 API 交互
```

## 依赖说明

| 依赖 | 用途 |
|------|------|
| tokio | 异步运行时 |
| axum | Web 框架 |
| reqwest | HTTP 客户端 |
| serde | 序列化/反序列化 |
| qrcode | 二维码生成 |
| clap | 命令行参数解析 |
| anyhow | 错误处理 |

## License

MIT

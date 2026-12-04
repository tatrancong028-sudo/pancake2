export type Agent = {
  id: string
  email: string
  name: string
  role: string
}

export type Conversation = {
  id: string
  psid: string
  page_id: string
  customer_name: string | null
  assigned_agent_id: string | null
  assigned_agent_name: string | null
  last_message_preview: string | null
  last_message_at: string | null
  unread_count: number
  created_at: string
  updated_at: string
}

export type Message = {
  id: string
  conversation_id: string
  direction: 'inbound' | 'outbound' | string
  body: string
  mid: string | null
  sender_agent_id: string | null
  created_at: string
}

const TOKEN_KEY = 'pancake_token'

export function getToken(): string | null {
  return localStorage.getItem(TOKEN_KEY)
}

export function setToken(token: string | null) {
  if (token) localStorage.setItem(TOKEN_KEY, token)
  else localStorage.removeItem(TOKEN_KEY)
}

async function request<T>(path: string, init: RequestInit = {}): Promise<T> {
  const headers = new Headers(init.headers)
  headers.set('Content-Type', 'application/json')
  const token = getToken()
  if (token) headers.set('Authorization', `Bearer ${token}`)

  const res = await fetch(`/api${path}`, { ...init, headers })
  if (!res.ok) {
    let message = res.statusText
    try {
      const body = await res.json()
      if (body?.error) message = body.error
    } catch {
      /* ignore */
    }
    throw new Error(message)
  }
  if (res.status === 204) return undefined as T
  return res.json() as Promise<T>
}

export const api = {
  login(email: string, password: string) {
    return request<{ token: string; agent: Agent }>('/auth/login', {
      method: 'POST',
      body: JSON.stringify({ email, password }),
    })
  },
  me() {
    return request<Agent>('/auth/me')
  },
  agents() {
    return request<Agent[]>('/agents')
  },
  conversations() {
    return request<Conversation[]>('/conversations')
  },
  messages(conversationId: string) {
    return request<Message[]>(`/conversations/${conversationId}/messages`)
  },
  reply(conversationId: string, body: string) {
    return request<Message>(`/conversations/${conversationId}/messages`, {
      method: 'POST',
      body: JSON.stringify({ body }),
    })
  },
  assign(conversationId: string, agentId: string | null) {
    return request<Conversation>(`/conversations/${conversationId}/assign`, {
      method: 'PATCH',
      body: JSON.stringify({ agent_id: agentId }),
    })
  },
  demoInbound(text: string) {
    return request<{ conversation: Conversation; message: Message }>(
      '/demo/inbound',
      {
        method: 'POST',
        body: JSON.stringify({ text }),
      },
    )
  },
}

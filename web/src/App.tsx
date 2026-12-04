import { useEffect, useState } from 'react'
import type { FormEvent } from 'react'
import { api, getToken, setToken } from './api'
import type { Agent, Conversation, Message } from './api'
import './App.css'

const POLL_MS = 2500

export default function App() {
  const [agent, setAgent] = useState<Agent | null>(null)
  const [bootstrapping, setBootstrapping] = useState(true)
  const [loginError, setLoginError] = useState<string | null>(null)
  const [email, setEmail] = useState('alice@pancake.local')
  const [password, setPassword] = useState('password')

  const [conversations, setConversations] = useState<Conversation[]>([])
  const [agents, setAgents] = useState<Agent[]>([])
  const [selectedId, setSelectedId] = useState<string | null>(null)
  const [messages, setMessages] = useState<Message[]>([])
  const [draft, setDraft] = useState('')
  const [busy, setBusy] = useState(false)
  const [status, setStatus] = useState<string | null>(null)

  useEffect(() => {
    const token = getToken()
    if (!token) {
      setBootstrapping(false)
      return
    }
    api
      .me()
      .then(setAgent)
      .catch(() => setToken(null))
      .finally(() => setBootstrapping(false))
  }, [])

  useEffect(() => {
    if (!agent) return
    let cancelled = false

    async function refreshList() {
      try {
        const [list, agentList] = await Promise.all([
          api.conversations(),
          api.agents(),
        ])
        if (cancelled) return
        setConversations(list)
        setAgents(agentList)
      } catch (err) {
        if (!cancelled) setStatus(String(err))
      }
    }

    refreshList()
    const id = window.setInterval(refreshList, POLL_MS)
    return () => {
      cancelled = true
      window.clearInterval(id)
    }
  }, [agent])

  useEffect(() => {
    if (!agent || !selectedId) {
      setMessages([])
      return
    }
    let cancelled = false

    async function refreshThread() {
      try {
        const msgs = await api.messages(selectedId!)
        if (!cancelled) setMessages(msgs)
      } catch (err) {
        if (!cancelled) setStatus(String(err))
      }
    }

    refreshThread()
    const id = window.setInterval(refreshThread, POLL_MS)
    return () => {
      cancelled = true
      window.clearInterval(id)
    }
  }, [agent, selectedId])

  async function onLogin(e: FormEvent) {
    e.preventDefault()
    setLoginError(null)
    setBusy(true)
    try {
      const res = await api.login(email.trim(), password)
      setToken(res.token)
      setAgent(res.agent)
    } catch (err) {
      setLoginError(String(err))
    } finally {
      setBusy(false)
    }
  }

  function logout() {
    setToken(null)
    setAgent(null)
    setSelectedId(null)
    setConversations([])
    setMessages([])
  }

  async function onReply(e: FormEvent) {
    e.preventDefault()
    if (!selectedId || !draft.trim()) return
    setBusy(true)
    setStatus(null)
    try {
      const msg = await api.reply(selectedId, draft.trim())
      setMessages((prev) => [...prev, msg])
      setDraft('')
      setConversations(await api.conversations())
    } catch (err) {
      setStatus(String(err))
    } finally {
      setBusy(false)
    }
  }

  async function onAssign(agentId: string) {
    if (!selectedId) return
    setBusy(true)
    setStatus(null)
    try {
      const updated = await api.assign(
        selectedId,
        agentId === '' ? null : agentId,
      )
      setConversations((prev) =>
        prev.map((c) => (c.id === updated.id ? updated : c)),
      )
    } catch (err) {
      setStatus(String(err))
    } finally {
      setBusy(false)
    }
  }

  async function injectDemo() {
    setBusy(true)
    setStatus(null)
    try {
      const res = await api.demoInbound(
        `Demo customer ping at ${new Date().toLocaleTimeString()}`,
      )
      setConversations(await api.conversations())
      setSelectedId(res.conversation.id)
      setStatus('Injected demo inbound message (no Meta required).')
    } catch (err) {
      setStatus(String(err))
    } finally {
      setBusy(false)
    }
  }

  if (bootstrapping) {
    return <div className="shell center">Loading…</div>
  }

  if (!agent) {
    return (
      <div className="shell center">
        <form className="login" onSubmit={onLogin}>
          <p className="brand">Pancake</p>
          <h1>Staff inbox</h1>
          <p className="muted">Messenger conversations for your team.</p>
          <label>
            Email
            <input
              value={email}
              onChange={(e) => setEmail(e.target.value)}
              autoComplete="username"
            />
          </label>
          <label>
            Password
            <input
              type="password"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              autoComplete="current-password"
            />
          </label>
          {loginError && <p className="error">{loginError}</p>}
          <button type="submit" disabled={busy}>
            Sign in
          </button>
          <p className="hint">
            Demo: alice@pancake.local / password
          </p>
        </form>
      </div>
    )
  }

  const selected =
    conversations.find((c) => c.id === selectedId) ?? null

  return (
    <div className="shell inbox">
      <aside className="sidebar">
        <header className="sidebar-head">
          <div>
            <p className="brand">Pancake</p>
            <p className="agent-line">{agent.name}</p>
          </div>
          <button type="button" className="ghost" onClick={logout}>
            Log out
          </button>
        </header>
        <div className="sidebar-actions">
          <button type="button" onClick={injectDemo} disabled={busy}>
            Inject demo message
          </button>
        </div>
        <ul className="conv-list">
          {conversations.length === 0 && (
            <li className="empty">No conversations yet.</li>
          )}
          {conversations.map((c) => (
            <li key={c.id}>
              <button
                type="button"
                className={c.id === selectedId ? 'conv active' : 'conv'}
                onClick={() => setSelectedId(c.id)}
              >
                <span className="conv-title">
                  {c.customer_name || c.psid}
                  {c.unread_count > 0 && (
                    <span className="badge">{c.unread_count}</span>
                  )}
                </span>
                <span className="conv-preview">
                  {c.last_message_preview || '—'}
                </span>
                <span className="conv-meta">
                  {c.assigned_agent_name
                    ? `Assigned: ${c.assigned_agent_name}`
                    : 'Unassigned'}
                </span>
              </button>
            </li>
          ))}
        </ul>
      </aside>

      <main className="thread">
        {!selected ? (
          <div className="center muted">Select a conversation</div>
        ) : (
          <>
            <header className="thread-head">
              <div>
                <h1>{selected.customer_name || selected.psid}</h1>
                <p className="muted">PSID {selected.psid}</p>
              </div>
              <label className="assign">
                Assign
                <select
                  value={selected.assigned_agent_id ?? ''}
                  onChange={(e) => onAssign(e.target.value)}
                  disabled={busy}
                >
                  <option value="">Unassigned</option>
                  {agents.map((a) => (
                    <option key={a.id} value={a.id}>
                      {a.name}
                    </option>
                  ))}
                </select>
              </label>
            </header>

            <div className="messages">
              {messages.map((m) => (
                <div
                  key={m.id}
                  className={
                    m.direction === 'outbound' ? 'bubble out' : 'bubble in'
                  }
                >
                  <p>{m.body}</p>
                  <time>
                    {new Date(m.created_at).toLocaleString()}
                    {m.direction === 'outbound' ? ' · you' : ' · customer'}
                  </time>
                </div>
              ))}
            </div>

            <form className="composer" onSubmit={onReply}>
              <textarea
                value={draft}
                onChange={(e) => setDraft(e.target.value)}
                placeholder="Reply to customer…"
                rows={2}
              />
              <button type="submit" disabled={busy || !draft.trim()}>
                Send
              </button>
            </form>
          </>
        )}
        {status && <p className="status">{status}</p>}
      </main>
    </div>
  )
}

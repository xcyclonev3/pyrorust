#!/usr/bin/env python3
"""Golden requests of pyrofork's send_todo, add_task_to_todo,
set_todo_tasks_completion and edit_message_checklist, with the TodoList,
TodoTask and to-do service messages they give: every request, the answers
given to them and what pyrofork returns or raises.

pyrofork's Client runs offline as a user: resolve_peer answers
inputPeerChannel(400, 4) for -1000000000400 and inputPeerUser(id, 7 * id) for
a user id.

    .venv/bin/python crates/pyrorust/tests/vectors/gen_todo_vectors.py
"""
import asyncio
import json
from io import BytesIO
from pathlib import Path

from pyrogram import Client, enums, raw, types
from pyrogram.raw.core import TLObject, Vector

OUT = Path(__file__).resolve().parent / "pyrofork_todo.json"
ME_ID = 5000000001
DATE = 1_700_000_000
SUPERGROUP = -1000000000400
r = raw.types

BOB = r.User(id=8, access_hash=56, first_name="Bob")
ANN = r.User(id=77, access_hash=539, first_name="Ann")
SUPER = r.Channel(id=400, access_hash=4, title="Super", photo=r.ChatPhotoEmpty(), date=DATE, megagroup=True)


def peer(chat_id):
    if chat_id > 0:
        return r.PeerUser(user_id=chat_id)
    return r.PeerChannel(channel_id=-1000000000000 - chat_id)


def text(t, *entities):
    return r.TextWithEntities(text=t, entities=list(entities))


def todo_media(*items, completions=None, append=False, complete=False):
    return r.MessageMediaToDo(todo=r.TodoList(
        title=text("Shopping", r.MessageEntityBold(offset=0, length=4)),
        list=[r.TodoItem(id=i, title=text(t)) for i, t in items],
        others_can_append=append, others_can_complete=complete), completions=completions)


def message(chat_id, msg_id, **kw):
    return r.Message(id=msg_id, peer_id=peer(chat_id), date=DATE, message="", out=True,
                     from_id=r.PeerUser(user_id=ME_ID) if chat_id < 0 else None, **kw)


def service(chat_id, msg_id, action, reply_to=None):
    return r.MessageService(id=msg_id, peer_id=peer(chat_id), date=DATE, action=action, out=True,
                            reply_to=reply_to and r.MessageReplyHeader(reply_to_msg_id=reply_to))


def updates(*items):
    return r.Updates(updates=list(items), users=[BOB], chats=[SUPER], date=DATE, seq=0)


def messages(*items, users=(BOB,)):
    return r.messages.Messages(messages=list(items), topics=[], chats=[SUPER], users=list(users))


async def main():
    client = Client("golden", api_id=1, api_hash="x", in_memory=True, no_updates=True)
    await client.storage.open()
    await client.storage.dc_id(2)
    await client.storage.user_id(ME_ID)
    await client.storage.is_bot(False)
    client.me = types.User(id=ME_ID, first_name="Me")
    captured, answers, queue = [], [], []

    async def resolve_peer(peer_id):
        if peer_id == SUPERGROUP:
            return r.InputPeerChannel(channel_id=400, access_hash=4)
        return r.InputPeerUser(user_id=peer_id, access_hash=7 * peer_id)

    async def invoke(query, *args, **kwargs):
        captured.append(query)
        answer = queue.pop(0)
        data = Vector(answer) if isinstance(answer, list) else answer.write()
        answers.append(data.hex())
        return TLObject.read(BytesIO(data))

    client.resolve_peer = resolve_peer
    client.invoke = invoke
    client.is_connected = True
    # A user the session knows (pyrofork's invoke, replaced here, would keep the users of the answers).
    await client.storage.update_peers([(77, 539, "user", None, None)])
    keyboard = types.InlineKeyboardMarkup([[types.InlineKeyboardButton("Go", callback_data="go")]])
    task = types.InputTodoTask
    listed = todo_media((1, "Milk"), (2, "Eggs"), completions=[
        r.TodoCompletion(id=2, completed_by=r.PeerUser(user_id=8), date=DATE + 3)], append=True)
    todo_message = message(8, 40, media=listed)
    added = r.MessageActionTodoAppendTasks(list=[r.TodoItem(id=3, title=text("Bread")),
                                                 r.TodoItem(id=4, title=text("Jam"))])

    cases = [
        ("send", lambda: client.send_todo(8, "Shopping **list**", [
            task(title="**Milk**"), task(title="Eggs", id=5), task(title="Bread")], can_append=True),
         [updates(r.UpdateNewMessage(message=todo_message, pts=1, pts_count=1))]),
        ("send every option", lambda: client.send_todo(
            SUPERGROUP, "Plan", [task(title="<b>a</b>", entities=[]), task(title="b", entities=[
                types.MessageEntity(type=enums.MessageEntityType.ITALIC, offset=0, length=1)]),
                                 task(title="c", id=-3), task(title="**d**")],
            entities=[types.MessageEntity(type=enums.MessageEntityType.BOLD, offset=0, length=4)],
            can_complete=True, parse_mode=enums.ParseMode.HTML, disable_notification=True,
            message_thread_id=3, reply_to_message_id=4, quote_text="<i>q</i>", schedule_date=None,
            protect_content=True, allow_paid_broadcast=True, message_effect_id=77, reply_markup=keyboard,
            quote_parse_mode=enums.ParseMode.MARKDOWN),
         [updates(r.UpdateNewChannelMessage(message=message(SUPERGROUP, 41, media=todo_media(
             (1, "a"), (2, "b"), (-3, "c"), complete=True)), pts=1, pts_count=1))]),
        ("send negative and zero ids", lambda: client.send_todo(8, "Ids", [
            task(title="p", id=-2), task(title="q", id=0), task(title="r")], parse_mode=enums.ParseMode.HTML,
            reply_to_message_id=4, quote_text="**q**"),
         [updates(r.UpdateNewMessage(message=message(8, 48, media=todo_media((1, "x"))), pts=1, pts_count=1))]),
        ("send several ids", lambda: client.send_todo(8, "Ids", [
            task(title="p", id=3), task(title="q"), task(title="r", id=7)]),
         [updates(r.UpdateNewMessage(message=message(8, 49, media=todo_media((1, "x"))), pts=1, pts_count=1))]),
        ("send scheduled", lambda: client.send_todo(8, "Later", [task(title="x")], schedule_date=__import__(
            "datetime").datetime.fromtimestamp(1_800_000_000)),
         [updates(r.UpdateNewScheduledMessage(message=message(8, 42, media=todo_media((1, "x")))))]),
        ("send business", lambda: client.send_todo(8, "Biz", [task(title="x")], business_connection_id="bc1"),
         [updates(r.UpdateBotNewBusinessMessage(connection_id="bc1", message=message(8, 43, media=todo_media(
             (1, "x"))), qts=1))]),
        ("add tasks", lambda: client.add_task_to_todo(8, 40, [task(title="**Bread**"), task(title="Jam", id=9)]),
         [messages(todo_message), updates(r.UpdateNewMessage(message=service(8, 44, added, reply_to=40),
                                                             pts=1, pts_count=1)), messages(todo_message)]),
        ("add tasks plain message", lambda: client.add_task_to_todo(8, 39, [task(title="x")]),
         [messages(message(8, 39))]),
        ("add tasks empty message", lambda: client.add_task_to_todo(8, 38, [task(title="x")]),
         [messages(r.MessageEmpty(id=38))]),
        ("add tasks no message", lambda: client.add_task_to_todo(SUPERGROUP, 45, [task(title="x")]),
         [r.messages.ChannelMessages(pts=1, count=1, messages=[message(SUPERGROUP, 45, media=todo_media())],
                                     topics=[], chats=[SUPER], users=[BOB]), updates()]),
        ("complete", lambda: client.set_todo_tasks_completion(8, 40, [1, 2], 3),
         [updates(r.UpdateNewMessage(message=service(8, 46, r.MessageActionTodoCompletions(
             completed=[1, 2], incompleted=[3]), reply_to=40), pts=1, pts_count=1)), messages(todo_message)]),
        ("incomplete", lambda: client.set_todo_tasks_completion(8, 40, incompleted_ids=[2]),
         [updates(r.UpdateNewMessage(message=service(8, 47, r.MessageActionTodoCompletions(
             completed=[], incompleted=[2])), pts=1, pts_count=1))]),
        ("complete nothing", lambda: client.set_todo_tasks_completion(8, 40), []),
        ("edit checklist", lambda: client.edit_message_checklist(8, 40, "New **title**", [
            types.TodoTask(id=2, title="**kept**", entities=[], is_completed=True), task(title="**new**"),
            task(title="x", id=9)], can_append=True, reply_markup=keyboard),
         [updates(r.UpdateEditMessage(message=message(8, 40, media=todo_media((2, "kept"), (10, "new"), (9, "x"))),
                                      pts=1, pts_count=1))]),
        ("edit checklist business", lambda: client.edit_message_checklist(
            8, 40, "T", [task(title="a", id=0), task(title="b")], business_connection_id="bc1"),
         [updates(r.UpdateBotEditBusinessMessage(connection_id="bc1", message=message(8, 40, media=todo_media(
             (0, "a"), (1, "b"))), qts=1))]),
        ("copy", lambda: client.copy_message(SUPERGROUP, 8, 50), [messages(message(8, 50, media=r.MessageMediaToDo(
            todo=r.TodoList(title=text("Shop Ann", r.MessageEntityBold(offset=0, length=4),
                                       r.MessageEntityMentionName(offset=5, length=3, user_id=77)),
                            list=[r.TodoItem(id=4, title=text("Milk", r.MessageEntityItalic(offset=0, length=4))),
                                  r.TodoItem(id=6, title=text("**Eggs**"))],
                            others_can_append=True),
            completions=[r.TodoCompletion(id=4, completed_by=r.PeerUser(user_id=8), date=DATE)])),
            users=(BOB, ANN)),
            updates(r.UpdateNewChannelMessage(message=message(SUPERGROUP, 51, media=todo_media((1, "Milk"))),
                                              pts=1, pts_count=1))]),
        ("edit checklist no message", lambda: client.edit_message_checklist(8, 40, "T", []), [updates()]),
    ]

    def entities(es):
        return [[e.type.name, e.offset, e.length] for e in es or []]

    def todo_task(t):
        return [t.id, t.title, entities(t.entities), t.is_completed, t.completed_by and t.completed_by.id,
                t.complete_date and int(t.complete_date.timestamp())]

    def described(m):
        if m is None:
            return {"message": None}
        todo = m.todo and [m.todo.title, entities(m.todo.entities), [todo_task(t) for t in m.todo.tasks],
                           m.todo.can_append, m.todo.can_complete]
        return {"message": [
            m.id, m.chat.id, m.service and m.service.name, todo,
            m.todo_tasks_added and [todo_task(t) for t in m.todo_tasks_added.tasks],
            m.todo_tasks_completed and m.todo_tasks_completed.ids,
            m.todo_tasks_incompleted and m.todo_tasks_incompleted.ids,
            m.reply_to_message_id, m.reply_to_message and m.reply_to_message.id,
            bool(m.scheduled), m.business_connection_id]}

    out = []
    for name, call, answer_queue in cases:
        captured.clear()
        answers.clear()
        queue[:] = answer_queue
        case = {"case": name}
        try:
            case.update(described(await call()))
        except ValueError as e:
            case["error"] = "ValueError"
        assert not queue, name
        case["requests"] = [q.write().hex() for q in captured]
        case["answers"] = list(answers)
        out.append(case)

    OUT.write_text(json.dumps({"cases": out}, indent=1) + "\n")
    print(f"{len(out)} cases -> {OUT}")


if __name__ == "__main__":
    asyncio.run(main())

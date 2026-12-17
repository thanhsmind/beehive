---
title: Supervisor riêng cho từng project, mở leader qua Paseo
audience: internal
size: M
ask: test
---

**Là gì:** Session anh tự mở trong một project trở lại làm supervisor. Nó nhận yêu cầu, nhờ bee mở một leader cùng project trong Paseo, báo cho anh khi leader hỏi, rồi chuyển câu trả lời của anh xuống. Không qua waggledance.

**Vì sao:** Hiện session anh mở là leader, vừa giao việc vừa tự làm. Anh muốn tách hai vai như bên waggledance, nhưng chạy độc lập.

**Nguồn gốc:** Anh hỏi ngày 2026-12-17 vì sao beehive chưa làm được việc này, rồi yêu cầu làm giống cách waggledance dùng Paseo.

**Chi phí và rủi ro:** Cỡ vừa. Mọi project có Paseo đều đổi vai session của anh. Không có Paseo thì giữ như cũ. Muốn tắt cho một project thì đặt `human_session_role = "leader"`.

**Anh cần làm:** Thử trên main sau khi gộp: mở một session mới trong beehive, giao một việc, rồi chấp nhận hoặc từ chối.

**Chuẩn xong:**
- Session mới trong beehive mở ra với board supervisor của bee.
- `bee lead dispatch` mở được một leader trong Paseo; câu hỏi của leader hiện trên `bee lead board`; câu trả lời của anh tới được leader.
- Waggledance vẫn chạy như cũ cho nhiều project.

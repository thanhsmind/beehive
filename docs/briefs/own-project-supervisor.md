# Supervisor riêng cho từng project, mở leader qua Paseo

**Vì sao:** Session anh tự mở trong một project hiện là leader, vừa giao việc vừa tự làm. Anh muốn nó là supervisor như bên waggledance: nhận yêu cầu, giao cho leader, báo lại khi leader cần anh. Nhưng không phải nhờ waggledance.

**Sẽ làm:**
- Session anh mở trong project là supervisor khi có Paseo (D1). Không có Paseo thì vẫn là leader như hiện nay, và lời mở đầu nói rõ vì sao (D4).
- Bee tự mở leader cùng project qua Paseo, gửi việc tiếp theo, gửi lời nhắc, đọc câu hỏi và yêu cầu quyền của leader, chuyển câu trả lời của anh xuống. Cách làm giống hệt waggledance (D3).
- Waggledance chỉ còn là supervisor của nhiều project và đường giao việc sang project khác (D2).

**Không làm:** không đổi waggledance, không đổi cách giao việc sang project khác.

**Your call:** không có gì cần anh quyết thêm. Các quyết định đã chốt theo yêu cầu ngày 17/12. Muốn tắt cho một project thì đặt `human_session_role = "leader"`.

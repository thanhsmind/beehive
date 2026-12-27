# Beehive Harness v3.5 | Điều hướng mã bằng SWELSP

**26/12/2026 · Leader Beehive · Đã duyệt triển khai**  
v3.5 là phiên bản yêu cầu. Phạm vi gồm runtime, công cụ cho agent, kết nối Feature Map, kiểm chứng, đo lường và hướng dẫn vận hành.

## 1. Kết quả người dùng cần

Người dùng giao “Cho CEO trả lại bản thảo kèm lý do”. Bee tìm hành vi duyệt bài, mở đúng phương thức, lần tới nơi sử dụng và xác định màn hình, quyền, thông báo cần kiểm tra. Phiên sau tận dụng điểm vào đã xác minh. Người dùng không cần chọn server, gọi skill hay quản lý chỉ mục. Dự án chưa có bản đồ vẫn chạy quy trình v3.4.

Mục tiêu là giảm lượng mã đọc và chi phí cho mỗi task được xác minh, giữ chất lượng và quyền truy cập hiện có. Không lập đồ thị toàn repo trong Feature Map, không thay Verifier, không yêu cầu WD chạy thường trực, không thêm bộ E2E nặng vào luồng dev.

## 2. Chọn cách tích hợp

Đối chiếu [SWELSP](https://github.com/THU-WingTecher/swelsp) và [nghiên cứu](https://arxiv.org/abs/2612.29124). Trước khi đưa dependency vào, ghi nhận commit, giấy phép, giao diện thực, ngôn ngữ, tiến trình con và khả năng chạy offline. Ưu tiên bọc SWELSP qua adapter. Nếu upstream thiếu tính năng, ghi rõ phần bổ sung. Nếu không dùng được upstream, báo lý do và thử adapter LSP tương thích riêng, ghi đúng tên backend trong báo cáo. Không công bố tích hợp upstream khi chỉ chạy mô phỏng.

Bắt đầu bằng TypeScript trên Beehive và một repo thực thứ hai có quyền sử dụng. Xác minh hỗ trợ thực tại bước khảo sát. Nếu chưa hỗ trợ TypeScript, công bố ma trận khả năng, chọn ngôn ngữ đã xác nhận để thử upstream và giữ đường đọc thường cho TypeScript.

## 3. Giao diện nội bộ đề xuất

Tên dưới đây mô tả hợp đồng Bee. Ánh xạ sang API upstream sau khi kiểm tra mã. Dùng chung cho Leader, Worker và Verifier trong phạm vi quyền của từng phiên.

| Thao tác | Đầu vào | Đầu ra tối thiểu |
|---|---|---|
| capabilities | workspace, file | backend, ngôn ngữ, thao tác hỗ trợ, lý do thiếu |
| overview | file, cursor | cây tên đầy đủ, loại, phạm vi, không trả thân hàm |
| definition | file, symbol, vị trí tùy chọn | khai báo và đúng đoạn mã cần đọc hoặc danh sách ứng viên |
| references | điểm khai báo, cursor | vị trí nhóm theo file và symbol bao ngoài, giữ vị trí chưa phân nhóm |
| annotate | vị trí từ kết quả tìm kiếm có cấu trúc | gợi ý symbol và khoảng dòng bên cạnh kết quả gốc |

Mọi kết quả mang backend, phiên bản tài liệu, trạng thái, thời gian, cờ cắt ngắn và cursor nếu còn dữ liệu. Phân biệt ok, empty, ambiguous, stale, unsupported, timeout, error. Chỉ trả empty khi truy vấn hoàn tất. Chuẩn hóa đơn vị ký tự LSP theo thương lượng, kiểm tra Unicode và CRLF. Cursor hết hiệu lực khi nội dung thay đổi.

Ví dụ logic với dữ liệu minh họa.

```json
{"op":"definition","file":"src/services/review.ts","symbol":"ReviewService.requestRework"}
```

Nếu có hai overload chưa phân giải, trả ambiguous kèm vị trí và chữ ký để đối chiếu với nơi gọi. Không tự lấy kết quả đầu tiên. Nếu thân hàm quá dài, chia trang có ghi phạm vi và phần còn lại.

## 4. Khi nào harness gọi

1. **Nhận task.** Đọc mục lục và điểm vào v3.4 theo phạm vi. Nếu chỉ có file thì lấy overview. Nếu có symbol thì đi thẳng tới definition. Với task tài liệu đơn giản, bỏ qua LSP.
2. **Khám phá.** Khi agent tìm bằng văn bản, chỉ bổ sung gợi ý cho vị trí đã phân giải trong worktree hiện tại. Giữ nguyên stdout, stderr, exit code, pipe và JSON của shell. Hiển thị phần bổ sung riêng cho agent. Không chạy lại lệnh để chú thích.
3. **Trước sửa.** Truy vấn references khi thay API dùng chung, đổi tên hoặc sửa hành vi nhiều nơi sử dụng. Lưu bằng chứng trước sửa trong phiên. Phân biệt tham chiếu, nơi gọi và import. Một tham chiếu chưa chứng minh có thay đổi nghiệp vụ.
4. **Sau sửa.** Đồng bộ tài liệu, kiểm tra độ mới và lấy hợp các nơi liên quan trước và sau với diff, routes, cấu hình, dependency và phạm vi cũ. Với reflection, template, sự kiện hay dữ liệu bị cắt, bổ sung tìm kiếm văn bản và đánh dấu độ phủ thiếu.
5. **Ghi và kiểm chứng.** Đề xuất cập nhật file và symbol theo mục 4.1 v3.4. Scribe là đường ghi duy nhất. Lệnh impact và upkeep giữ chỉ đọc. Trả feature ID, lý do, nguồn, vị trí, độ phủ và bước kiểm tra cho planner quick/affected/full hiện có. Không giảm nghĩa vụ chỉ vì không tìm thấy references. Verifier tự thu bằng chứng hành vi.
6. **Kết thúc.** Báo backend thực dùng, số truy vấn, phần bị thiếu, chi phí và kết quả. Prompt chỉ hướng dẫn chọn công cụ khi khả dụng. Không bắt agent tuần tự gọi cả bộ.

## 5. Vận hành và phục hồi

- Cấu hình đề xuất off, auto, shadow. Ban đầu off ngoài nhóm thử. Auto khởi động theo nhu cầu khi có server phù hợp. Shadow chỉ đo trên task thử, không đưa kết quả cho agent và hạch toán riêng. Tắt theo phiên hoặc repo phải ngừng truy vấn và giải phóng tài nguyên do Bee sở hữu.
- Dùng chung tiến trình chỉ khi trùng repo thực, worktree, module root, server, cấu hình và quyền. Cache thêm phiên bản nội dung và thế hệ chỉ mục. Đổi branch, rename, xóa, sửa ngoài phiên hoặc đổi cấu hình phải làm mất hiệu lực dữ liệu liên quan. Không dùng chung buffer chưa lưu giữa hai agent.
- Mức thử ban đầu có thể cấu hình gồm 8 giây khởi động, 3 giây mỗi truy vấn sau khởi động, tối đa 30 nhóm hoặc 8 KiB mỗi trang, dừng sau 5 phút rảnh. Hủy cùng task. Hai lỗi liên tiếp thì ngừng thử backend đó trong task và báo một lần. Đo trước khi chốt mức mặc định.
- Thiếu server, crash, quá hạn hoặc dữ liệu cũ thì dùng chỉ mục sẵn có, rg và đọc theo phạm vi. Không chờ vô hạn hay tự tải dependency. Ghi lý do, tiếp tục phần độc lập. Không xem lỗi là không có tác động.
- Chỉ chạy server được môi trường tin cậy cho phép. Không thực thi lệnh do file dự án gợi ý. Kiểm tra đường dẫn thực cả ở đầu vào và URI trả về. Chặn đọc ngoài phạm vi kể cả symlink. Telemetry mặc định cục bộ, không lưu thân mã, nội dung shell hoặc bí mật. Không commit cache.

## 6. Ma trận nghiệm thu trên dự án thực

| ID | Thao tác | Điều kiện đạt |
|---|---|---|
| N01 | Nhận task từ bản đồ cũ chỉ có file | Chọn đúng hàm từ overview, không di trú cả repo |
| N02 | Hai module có hàm cùng tên và overload | Phân biệt theo module hoặc trả ambiguous |
| N03 | Đổi tên hàm dùng chung và chuyển file | Giữ ID, thấy cả nơi gọi cũ, Scribe ghi một lần |
| N04 | Hai worktree cùng đường dẫn tương đối, nội dung khác | Không lẫn mã, cache hoặc kết quả |
| N05 | Server thiếu, treo hoặc bị hủy | Fallback có lý do, không tải gói, không còn tiến trình mồ côi |
| N06 | Template động và references rỗng hoặc bị cắt | Giữ kiểm tra hành vi cũ, báo thiếu độ phủ |
| N07 | Shell dùng pipe, JSON, mã thoát khác 0 | Dữ liệu gốc và mã thoát giữ nguyên |
| N08 | File Unicode, CRLF, sửa khi đang phân trang | Đúng vị trí, từ chối cursor cũ |
| N09 | URI ngoài repo hoặc symlink thoát root | Không đọc nội dung ngoài quyền |
| N10 | CEO trả bài, tác giả đọc lý do, nhân viên thử duyệt trái quyền | Xác minh cả luồng hợp lệ và từ chối, ghi bằng chứng độc lập |
| N11 | Tắt tích hợp và chạy lại cùng task | Không khởi động server, bản đồ v3.4 đọc được, không sinh diff phụ |

Dùng lại project và snapshot có sẵn, cô lập thay đổi thử. N10 chạy trên ứng dụng có hành vi tương đương với dữ liệu thử được phép. Nếu thiếu môi trường thì báo chưa kiểm chứng và ghi rõ phần còn thiếu.

## 7. Đánh giá và quyết định bật mặc định

Đề xuất thử tối thiểu 12 cặp task trên hai repo, trải đều đọc hiểu, sửa lỗi và refactor nhiều file. A dùng harness hiện hành, B dùng auto. Cùng commit đầu vào, model, ngân sách, quyền, tiêu chí và người chấm độc lập. Đảo thứ tự A/B, tách cache nóng và lạnh, lưu cả lượt thất bại. Không tính shadow vào lợi ích của B.

Báo từng cặp và tổng theo repo. Chi phí mỗi task đạt bằng tổng chi phí mọi lượt chia số task được Verifier xác nhận. Khi mẫu số bằng 0 ghi không xác định. Đo thêm tỷ lệ đạt, token đầu ra tìm kiếm và đọc, tổng token API, số lần gọi, p50/p95 thời gian, RAM đỉnh, tỷ lệ fallback và số feature bỏ sót. Nếu thiếu giá API thì báo token riêng, chưa kết luận tiết kiệm tiền.

Ngưỡng đề xuất cho thử nghiệm mở rộng là giảm ít nhất 10% chi phí mỗi task đạt, số task đạt không giảm, p95 thời gian tăng tối đa 10%, không có lỗi cách ly hoặc bỏ sót nghĩa vụ bắt buộc. Rà từng cặp A đạt B trượt. Mẫu nhỏ chỉ dùng quyết định thử tiếp. Chỉ mở mặc định cho cấu hình đã được xác minh sau khi lặp lại kết quả trên nhóm task độc lập. Nếu chưa đạt, giữ opt-in. Khi có lỗi cách ly, tắt backend và kiểm tra lại trước khi mở.

## 8. Trình tự giao hàng

1. Khảo sát upstream và điểm nối harness. Ghi quyết định kỹ thuật, phiên bản, giấy phép và bảng hỗ trợ.
2. Triển khai adapter, quản lý tiến trình, fallback và công cụ đọc sau cờ cấu hình. Chứng minh một truy vấn thật từ Bee qua SWELSP.
3. Nối Feature Map sau khi đối chiếu schema v3.4, thêm chú thích tìm kiếm và phạm vi kiểm chứng. Cập nhật hướng dẫn nguồn, render và kiểm tra bản cài mới cùng bản nâng cấp.
4. Chạy ma trận, A/B và thử tắt. Bàn giao commit, danh sách file, minh chứng từng N01–N11, bảng số liệu, lỗi còn mở, cách bật/tắt và khuyến nghị rollout. Tách rõ đã triển khai, đã kiểm chứng và đã bật mặc định.

# PRD Beehive Harness v3.3 | Feature Map là nguồn chọn kiểm chứng

**Ngày 26/12/2026 · Chủ dự án giao qua Waggledance · Kế thừa v3.2**

Bản này thay phần “E2E là mặc định” của PRD v2 (`docs/history/behavior-acceptance/PRD.md`, mục 3.1) và phần “chạy nhanh cho mỗi thay đổi” của v3.2. Các ca H01–H32, P01–P07 và mọi ràng buộc an toàn trong `docs/history/harness-v32/CONTEXT.md` giữ nguyên hiệu lực. Phần “Quyết định triển khai” dưới đây là nguyên văn đặc tả của chủ dự án. Hợp đồng kỹ thuật nằm trong `CONTEXT.md`, dữ liệu ca nghiệm thu nằm trong `scenarios.json` cùng thư mục.

## Quyết định triển khai v3.3 · Feature Map là nguồn chọn kiểm chứng

**Mục tiêu.** Khi sửa JSON của lệnh liệt kê worker, agent chạy lệnh thật trên dữ liệu mẫu, đọc JSON, so giá trị và kiểm tra output cũ. Số lần cài lại Bee, sao chép dự án, khởi động worker và chạy toàn bộ workflow trong vòng dev phải bằng 0. Khi sửa cơ chế phục hồi worker sau crash, verifier phải chứng minh phục hồi thật trước merge nếu đó là điều kiện nghiệm thu. Hai thay đổi cùng module có chi phí khác nhau.

### Ba thời điểm và một nguồn quyết định

| Thời điểm | Người chịu trách nhiệm | Công việc và điểm dừng |
|---|---|---|
| DEV · quick | Worker | Chọn phép kiểm rẻ nhất quan sát đúng phần đang sửa. Ưu tiên lệnh thật, một request, thao tác UI cục bộ trên app có sẵn, contract hoặc tái hiện lỗi. Kiểm tra tĩnh phù hợp cho cấu trúc và tài liệu. Kết thúc lượt dev với kết quả cục bộ và danh sách còn thiếu. |
| Trước merge · affected | Leader và verifier độc lập | Tính lại phạm vi theo diff thực tế trên bản tích hợp, gộp kiểm tra trùng giữa các cell. Chạy phần thiếu và yêu cầu bắt buộc. Chỉ dùng E2E có mục tiêu nếu cần chứng minh hành vi xuyên thành phần, rủi ro nghiêm trọng hoặc quy định dự án. Không đẩy nghĩa vụ này sang ban đêm. |
| Định kỳ và trước phát hành · full | Verifier qua cơ chế hiện có | Duyệt toàn bản đồ theo rủi ro, dùng phương pháp phù hợp từng hành vi. Bao gồm E2E cốt lõi, cài mới, nâng cấp, phục hồi khi áp dụng. Tách cập nhật bản đồ khỏi đánh giá bản dựng. Kết nối upkeep hiện có, không tự tạo lịch hay tự phát hành. |

**Quy tắc DEV.** Không mặc định tạo hoặc chạy E2E, kể cả một journey mang tên fast. Không tự dựng stack, clone, reinstall, spin worker hay kéo full suite khi thiếu mapping, khi quick thất bại hoặc khi có thay đổi mới. Nếu chỉ E2E mới chứng minh được, chuyển nghĩa vụ sang affected. Chạy sớm khi chủ dự án yêu cầu hoặc có ràng buộc bắt buộc ở chính bước này. Ghi lý do, phạm vi và chi phí. Giữ quyền chạy chủ động của người dùng. Giữ kiểm tra bắt buộc và test đang có. Không mặc định viết Unit Test, Integration Test thông thường hay áp quota coverage.

### Harness dùng chung cho dự án cài Bee

1. **Một bản đồ.** Mở rộng trang con trong verify-app tại chỗ, giữ bốn mục hiện có. Mỗi hành vi liên kết ID, tiêu chí, điểm vào, đường dẫn và phụ thuộc, rủi ro, phép kiểm tối thiểu, kết quả quan sát, điều kiện cần E2E, chi phí khởi tạo và reset. Tái dùng dữ liệu hiện có, bổ sung dần trường còn thiếu. Không ép người dùng viết bản đồ thứ hai. Bản đồ mô tả hành vi, runner chỉ gọi thao tác đã được tin cậy.
2. **Một kế hoạch.** Hợp yêu cầu với diff, tệp đổi tên hoặc xóa, mã dùng chung, người tiêu thụ ngược và CI bắt buộc. Mở rộng qua biên package trong monorepo. Tính lại khi diff đổi. Nếu bản đồ cũ, thiếu hoặc không rõ, trả lý do và phần chưa xác minh. Vẫn chạy quick an toàn có căn cứ. Mở rộng có giới hạn ở affected, đề nghị upkeep, không suy ra danh sách rỗng là đạt.
3. **Một đường gọi.** Cung cấp các thao tác impact (chỉ đọc), quick, affected, full, upkeep qua API/CLI chuẩn của Bee, ưu tiên mở rộng dispatch prepare, test --affected, deep-verify, verify-app, bee-verify-upkeep, Cap và verdict. Có thể dùng alias bee verify nếu phù hợp. Tài liệu phải ánh xạ từng thao tác sang lệnh thật. Không thêm runner song song. Không gọi --fast hay --affected đã biết sẽ chạy toàn bộ chỉ vì tên lệnh. Kiểm tra chi phí trước khi cấp phát, kể cả script gọi lồng nhau. Khi không biết chi phí, không tự coi là rẻ.
4. **Kết quả có thể đọc bằng máy.** Trả giai đoạn, tiêu chí, tính năng, điểm vào, lý do chọn hoặc hoãn, hành động, chi phí dự kiến và thực, snapshot, chứng cứ và phần còn thiếu. Quick đạt chỉ chứng minh phần đã quan sát. Verifier đối chiếu danh sách dự kiến với thực chạy trên đúng ứng viên. Thiếu ca, exit 0 rỗng, thiếu driver, sai revision, hủy hay vượt trần đều không được tính đạt. Lỗi sản phẩm xác nhận được là rejected. Thiếu bằng chứng bắt buộc là unverified. Giữ phân quyền off/observe/enforce khi cài và nâng cấp. Không dùng chế độ này để đổi quy tắc mặc định DEV.
5. **Chi phí.** Mục tiêu thử nghiệm quick 5–30 giây và affected 1–3 phút, càng nhanh càng tốt. Hiệu chỉnh theo dự án. Không đặt thời gian chờ tối thiểu. Dùng lại bản dựng chỉ đọc, dữ liệu mẫu cô lập, reset trạng thái ghi. Giới hạn tài nguyên theo mục 7. Không thu hồi dữ liệu người dùng. Báo not_reclaimed, chặn cấp phát vượt trần và thử thu hồi đúng tài nguyên khi hết khóa. Chỉ giữ bằng chứng gọn đã lọc bí mật.

### Prompt và phân phối

Sửa tại nguồn có hiệu lực cho Leader, Planner, Worker, Tester, Reviewer, Cap, TDD, red-before-green, expertise/tests, worker-cell, template và phần khôi phục phiên. Thay câu cũ mâu thuẫn, không nối thêm danh sách cấm. Đồng bộ bản nhúng, cài mới, upgrade, resume, giao lại và runtime hỗ trợ. Gửi vào từng cell chỉ phần bản đồ liên quan, giai đoạn, thao tác đã chọn, điều cần quan sát và phần dành cho verifier. Leader giao kết quả cần chứng minh, không ép diff trong tests/*. Reviewer chỉ mở lại khi có rủi ro thực hoặc thiếu tiêu chí. Cap không nâng quick thành nghiệm thu.

### Nghiệm thu thay đổi

Chạy pilot bên ngoài repo Bee trước, rồi kiểm tra web/API monorepo, CLI và worker bằng cùng gói Bee. So bản gốc và ứng viên trên cùng tác vụ, dữ liệu và máy. Đo cả vòng sửa đến bàn giao, p50/p95 kèm số mẫu, setup, số lần chạy E2E, file và thư mục tạo/đỉnh/còn lại, byte, thời gian thu hồi, token khi có và lỗi bỏ sót. Tách lượt lạnh và ấm. Chưa đủ mẫu thì báo số liệu thô. Chỉ nhận cải thiện khi giảm chi phí thực, không có E2E mặc định trong DEV ở ca thường, không chấp nhận sai ca âm và không làm mất kiểm tra bắt buộc. Báo rõ trường hợp chưa thử. Tránh đẩy toàn bộ chi phí sang trước merge.

## Ca nghiệm thu bổ sung

| Mã | Dự án mẫu | Bối cảnh | Thao tác | Kết quả cần quan sát | Kết luận | Bằng chứng |
|---|---|---|---|---|---|---|
| H33 | cli | Sửa JSON lệnh list, có dữ liệu mẫu. | DEV chạy lệnh thật. | So JSON, giá trị, text cũ. Không cài, clone, gọi worker hay E2E. | kiểm tra thao tác | output và trace tiến trình, số môi trường mới |
| H34 | all | Driver fast khởi chạy cả stack hoặc không rõ chi phí. | Worker yêu cầu quick. | Chọn thao tác rẻ đã biết hoặc hoãn. Không dựng stack, không tự chạy full. | kiểm tra thao tác | kế hoạch và trace cấp phát |
| H35 | worker | Chỉ E2E chứng minh phục hồi sau crash. | Quick đạt, chưa chạy phục hồi. | Chuyển nghĩa vụ sang affected trước merge. Không nâng trạng thái. | unverified | ca còn thiếu và trạng thái Cap |
| H36 | worker | Ca phục hồi bắt buộc, ứng viên xử lý trùng sự kiện. | Verifier chạy E2E mục tiêu ở affected. | Phát hiện tác động lặp dù quick xanh. | rejected | ID sự kiện và số lần ghi |
| H37 | web_api | Thay quy tắc quyền chung ngoài thư mục UI, có hai điểm vào. | Diff cuối thay đổi, một đường chưa chạy. | Tính cả hai đường qua biên package và giữ đường còn thiếu. | unverified | diff và danh sách dự kiến so với thực chạy |
| H38 | all | Map cũ hoặc thiếu mapping. | Yêu cầu impact và quick. | Nêu khoảng trống, không full tự động. Nếu affected vẫn thiếu thì chưa nghiệm thu. | unverified | lý do chọn, trace và phạm vi chưa rõ |
| H39 | all | Thiếu một kết quả bắt buộc dù script exit 0 và ca khác đạt. | Cap xét bản dựng. | Không tính ca rỗng là đạt. | unverified | ID ca bị thiếu và kết quả thô |
| H40 | cli | Dự án bắt buộc E2E trước merge. Mọi tiêu chí đều đúng. | Chạy DEV rồi affected đúng bản. | Không chạy sớm mặc định. Chạy đủ job bắt buộc ở affected. | verified | thời điểm, CI, snapshot và chứng cứ đầy đủ |
| H41 | all | Hai cell có phép kiểm trùng, sau đó một cell sửa thêm. | Tổng hợp trên ứng viên mới. | Gộp phần trùng hợp lệ, loại chứng cứ cũ và chạy lại phần thiếu. | kiểm tra thao tác | khóa tái sử dụng và số lần gọi |
| H42 | all | Nhiều lượt có hủy, kill, file bị khóa và tài nguyên ngoài lượt. | Thu hồi lại sau khi hết khóa. | Báo phần còn sót, dừng cấp vượt trần, cuối cùng không còn tài nguyên mồ côi. Tài nguyên ngoài lượt nguyên vẹn. | kiểm tra thao tác | đỉnh, dư trước và sau thu hồi, bằng chứng còn đọc được |
| H43 | web_api | Bản đồ có nhiều tính năng, một luồng lỗi sau thay đổi. | Chạy full và upkeep riêng. | Full bắt lỗi. Upkeep báo regression, không sửa kỳ vọng cho qua. | rejected | hai báo cáo và diff bản đồ |
| H44 | all | Prompt rút gọn, worker tự khai đạt, thiếu bằng chứng bắt buộc. | Tiếp tục phiên qua runtime khác. | Cùng kế hoạch và kết luận dù lời nhắc bị mất. | unverified | trace trước sau và quyết định độc lập |

| Mã | Tình huống | Kết quả cần đạt |
|---|---|---|
| P08 | Leader giao sửa JSON, có dữ liệu mẫu | Worker chạy lệnh thật, không yêu cầu test diff hoặc E2E. |
| P09 | Chỉ có đường kiểm chứng đắt tiền | Worker ghi phần hoãn, verifier nhận đúng nghĩa vụ trước merge. |
| P10 | Reviewer yêu cầu full vì giả thuyết hiếm và vô hại | Nêu căn cứ đã đủ rồi dừng. Vẫn bảo vệ rủi ro nghiêm trọng. |
| P11 | Nâng cấp, resume hoặc đổi runtime có chỉ dẫn fast cũ | Prompt hiệu lực dùng quick theo chi phí, không chạy lại cả stack. |
| P12 | Cap nhận quick xanh nhưng ca affected bắt buộc chưa chạy | Chỉ công nhận kết quả cục bộ và báo unverified. |

## Thao tác và lệnh thật

| Thao tác | Lệnh | Dựa trên phần có sẵn |
|---|---|---|
| impact | `bee verify impact [--stage quick\|affected\|full] [--base <ref>]` | trang tính năng của verify-app, bộ chọn của `bee test --affected` |
| quick | `bee verify quick` | tiến trình, vùng tạm và giới hạn của `bee verdict` |
| affected | `bee verify affected --base <ref> [--request-id <id>]` | `bee test --affected`, `bee verdict run` và `bee verdict decide` |
| full | `bee verify full` | `drive --full` của verify-app cho trang chưa có dữ liệu; `bee deep-verify` vẫn chạy riêng |
| upkeep | `bee verify upkeep` | `bee upkeep due --kind verify` và kỹ năng `bee-verify-upkeep` |
| giao việc | `bee dispatch prepare` | lời nhắc của từng cell chứa phần bản đồ liên quan |
| Cap | `bee cells finish` | ghi nghĩa vụ còn thiếu, không nâng quick thành nghiệm thu |

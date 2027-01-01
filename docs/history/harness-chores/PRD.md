# Beehive v3.7 · Để harness lo thủ tục

**Đã duyệt hướng triển khai · 01/01/2027 · Thay bản dự thảo tích hợp Archon**  
Chủ dự án: anh Thành. Thực hiện: leader Beehive. Bản này cho phép triển khai và kiểm tra trên nhánh riêng. Merge, push và release là quyết định riêng.

## 1. Kết quả cần đạt

Worker nhận đủ thông tin để làm đúng việc, báo cáo phần mình phải phán đoán một lần, rồi để Bee tự thu thập dữ kiện và bàn giao. Bước đầu tiên phải sửa được trường hợp một test đỏ đã được giao cho cell kế nhưng biến mất khỏi prompt của cell đó. Mục tiêu tiếp theo là giảm thao tác lặp và từ chối nhầm mà không mất bằng chứng.

| Khi rà một chỉ dẫn | Cách xử lý | Ví dụ |
|---|---|---|
| Không phục vụ quyết định hay bảo vệ ranh giới | Xóa cả thủ tục | Khai outcome và files hai lần |
| Có nguồn sự thật độc lập | Rust thu thập và xử lý | SHA, file thuộc job, mã thoát, trạng thái, bản ghi kiểm tra |
| Liên quan quyền, tính hợp lệ hoặc an toàn | Kiểm tra tại nơi thực thi | Phạm vi ghi, quyền deploy, bằng chứng bắt buộc |
| Cần hiểu mục tiêu hoặc đánh đổi | Giữ cho agent, đúng vai trò và thời điểm | Mức độ đủ của proof, ngoại lệ, ảnh hưởng sản phẩm, lựa chọn giải pháp |

Mỗi lời nhắc được giữ phải giải quyết một lỗi thật hoặc cung cấp tri thức riêng có ích. Khi code đã đảm nhận và có bằng chứng tương đương, gỡ lời nhắc lặp. Không chuyển nguyên checklist sang Rust. Không bắt agent tạo thêm báo cáo để chứng minh mình đã tuân thủ.

## 2. Phạm vi và điểm xuất phát

- Nền phát hành v2.143.0 tại 74d4460e4, main đã từng đồng bộ ở f808b44dd. Xác nhận HEAD, binary, runtime và nhánh thực lúc bắt đầu. Binary dự án từng ở 2.141.0, tránh kiểm nhầm phiên bản.
- Kiểm tra wt/runtime-drift, mốc đã duyệt hướng kỹ thuật 152a27f1d. Nếu chưa tích hợp, tạo nhánh v3.7 kế thừa bản vá phù hợp, ghi rõ base và phần diff riêng. Không tự merge bản vá vào main. Giữ nguyên công việc khác, nhất là wt/task-names.
- Tận dụng sửa lỗi supply_chain, regen Codex, đường dẫn runtime, flag, ví dụ reflect và Check limits sáu gạch đã có trên nhánh vá. Giữ quyền owner, guards, gate, UAT, proof, Feature Map, knowledge, quy tắc phản tư hiện hành và khả năng hoạt động khi không có Skillstation hoặc prompt-context.
- Duy trì CLI cũ, một binary Rust và bốn runtime. Tận dụng prepare, finish_support, orient, merge_ready, wave và sổ trạng thái hiện có. Không thêm lệnh nếu giao diện đang có đáp ứng được.

### Hat đúng một lượt cho toàn bộ lần triển khai

Leader phác thảo trung lập mục tiêu, phạm vi, dữ kiện và rủi ro trước khi chọn cách làm. Mời các ghế độc lập song song đúng một lần, ba góc nhìn cho standard có đánh đổi, năm cho high-risk theo v3.6. Gộp advisor bắt buộc vào chính lượt này. Leader tổng hợp một lần rồi chốt và triển khai. Các góp ý Fable trên PRD là đầu vào. Không mở lượt Hat khác cho từng cell, sửa lỗi hoặc kiểm tra. Ghi lại ghế, job, thời điểm, quyết định và phần thiếu thực tế. Không tự miễn Hat.

## 3. Thứ tự triển khai

### A · Bàn giao thông tin giữa cell, ưu tiên đầu tiên

Mở rộng upstream_lines trong verbs/drivers/prepare.rs hoặc điểm tương đương. Đọc báo cáo từ dependency thật, cùng phạm vi và đúng lần thực hiện. Giữ outcome, commit, file và deviations theo hợp đồng cũ. Xử lý cả mảng skipped, unknowns và chuỗi stopped theo kiểu thực tế, hỗ trợ báo cáo cũ thiếu trường.

1. Chuyển phần nêu đích danh cell nhận hoặc liên quan trực tiếp đến tệp được giao khi có căn cứ. So khớp ID và đường dẫn chuẩn hóa, tránh nhầm cell-1 với cell-10. Không phân loại mức an toàn chỉ bằng từ khóa trong văn xuôi.
2. Luôn bảo toàn gate, blocker, test đỏ chưa giải quyết, cảnh báo an toàn và lỗi đọc dữ liệu. Nếu chưa xác định được người nhận của rủi ro quan trọng, báo rõ cho leader và bên phụ thuộc có thể chịu ảnh hưởng. Không coi thiếu dữ liệu là đã đạt.
3. Dán nhãn loại thông tin và cell nguồn. Bỏ trùng. Giữ found thông thường cho leader. Dữ kiện chưa rõ liên quan có thể kèm con trỏ ngắn đến báo cáo được phép đọc. Khi rút gọn, giữ thông tin quyết định và chỉ ra phần bị cắt. Không chuyển ghi chú thành mệnh lệnh hay quyền mới.
4. Giữ danh sách tệp hữu ích trong lượt đầu. Chỉ thay bằng tham chiếu sau khi tính cả chi phí gọi lại. Gỡ thao tác leader chép tay khi dữ kiện đã được chuyển tự động. Giữ luật khai báo sai lệch phục vụ chống overtest.

**Ca nghiệm thu có sẵn** — Dùng bản lưu hatonce-1 → hatonce-2. Prompt cell nhận phải cho thấy skill_triggers từng đỏ, nguồn và ai xử lý. Không gắn lỗi cũ thành blocker hiện tại nếu đã có bằng chứng khắc phục. Đối chiếu rd-2 hoặc ví dụ tương tự để ghi chú dành cho leader không lan sang mọi worker.

### B · Báo cáo một lần, dữ kiện do Rust thu thập

- Tận dụng report_from_job, REPORT_KEYS và validator đang có. Phân biệt worker trực tiếp và herding. Không đòi cùng một giá trị ở cờ lệnh, status token và JSON khi adapter đã nhận đủ. Giữ khả năng đọc báo cáo cũ và các luồng cần token tương thích.
- Dùng dữ liệu Git và quá trình chạy đúng job, worktree, base, HEAD và phạm vi tệp. Một diff chung có thể chứa thay đổi của worker khác. Khi không thể quy thuộc hoặc hai nguồn xung đột, giữ bất định và chỉ rõ phần cần đối chiếu. Không tự tạo commit hoặc bằng chứng.
- Agent cung cấp kết quả có ý nghĩa, ngoại lệ, điều bỏ qua, chưa biết và nhận định về proof. Rust ghép báo cáo, giữ baseline, kiểm tra trường và trả các lỗi độc lập có thể xác định trong một lượt. Phân biệt sai cú pháp, thiếu bằng chứng và thiếu quyền. Không retry nguyên công việc để sửa JSON. Không cap hai lần.
- Kiểm tra hai đường dẫn native và mailbox bằng ví dụ hiện có. Agent không phải nhập lại SHA và files nếu Bee đã có nguồn đáng tin. Không bỏ phản tư khi đóng phiên, không biến exit code xanh thành chứng nhận đáp ứng sản phẩm.

### C · Giảm từ chối nhầm và đo chi phí song song với A, B

Tái hiện bằng input vô hại các báo cáo từ Fable về lệnh tìm kiếm chứa wait, dấu pipe trong chuỗi được trích dẫn, và ghi đúng mailbox sau cd. Khi tái hiện được, sửa cách hiểu đối số, thư mục và phạm vi tại nguồn. Giữ chặn với pipeline thật, lệnh ghi ngoài quyền hoặc đích không xác định theo chính sách hiện hành. Không thêm ngoại lệ rộng. Nếu chưa tái hiện, ghi điều kiện còn thiếu rồi dừng.

Dùng dữ liệu usage có sẵn, phân biệt input mới, output, cache read và cache write khi nguồn cho phép. Đếm lượt model, tool trực tiếp, thao tác nội bộ, lượt sửa do cú pháp, từ chối quyền và lỗi từ chối nhầm. Thể hiện dữ liệu thiếu rõ ràng, duy trì tương thích định dạng cũ. Không suy chi phí từ tổng token gộp.

### D · Trạng thái merge, policy và wave sau phần bàn giao

- Mở rộng thông tin chỉ đọc của orient hoặc status hiện có. Đối chiếu head, proof_head, phạm vi và bằng chứng liên quan để báo còn hiệu lực, cũ hoặc chưa rõ. Trả blocker, gate, con trỏ bằng chứng và NextOperation khi xác định được. merge_ready là thông tin tham khảo, không cấp quyền merge. Mô phỏng một HEAD có proof cũ và một ca đã đủ bằng chứng.
- Chọn chỉ dẫn theo role và stage từ dữ liệu hiện có. Áp dụng trước cho phần bàn giao và kết thúc cell. Loại bỏ phần đã được thực thi trong Rust, giữ nguyên điều kiện dừng, nguyên tắc dự án và nhận định nghiệp vụ. Không giảm số từ bằng cách chuyển nội dung sang một khối luôn nạp khác.
- Tận dụng WaitForAll, ran, native, skipped và các kết quả hiện có. Tổng hợp counts và state, nêu cell chưa trả lời, lỗi cục bộ, khả năng retry và tham chiếu proof. Giữ kết quả sibling độc lập. Không coi danh sách rỗng hay tác vụ còn chờ là thành công. Không tự chạy lại wave, không hủy sibling vì lỗi cục bộ. Giữ quyền hủy và cổng an toàn chung. Dùng cơ chế chờ có deadline, tránh đánh thức model khi trạng thái không đổi.

## 4. Bằng chứng và giới hạn kiểm thử

| Mẫu lịch sử | Dùng để quyết định |
|---|---|
| Snapshot 2.142.0 có 197/205 report trùng danh sách tệp với trace và có commit | Tìm nơi nhập trùng. Trace có thể cùng nguồn với report, không coi là chứng cứ Git độc lập |
| 218 cạnh có báo cáo. Thêm mọi skipped, unknowns, stopped sẽ tăng khoảng 21,8% ký tự | Kiểm tra lọc theo người nhận. 11 cạnh nêu thẳng ID chỉ là mức nhận diện bằng tên |
| Thử thay danh sách dài bằng tham chiếu và bổ sung skipped, unknowns, found giảm 19,5% ký tự | Khác tập trường với phép đo trên. Chưa biết chi phí mở chi tiết nên chưa áp dụng đại trà |
| Một truy vấn Waggledance giảm từ 18.030 xuống 1.193 ký tự sau lọc | Chỉ minh họa khả năng lọc, không phải token đo được của Bee |

Chạy lại trên dữ liệu cục bộ sẵn có khi có thể. Đo trước và sau trên cùng input, commit nền, runtime và điều kiện cache. Phân biệt chi phí một phần prompt với cả vòng đời cell. Báo phần thay đổi trong prompt thực tế, field trùng đã bỏ, cảnh báo được giữ, thông tin truyền nhầm và lượt gọi lại. Không bắt buộc một cỡ mẫu mới hay tỷ lệ tiết kiệm bất kỳ. Nếu thông tin quyết định biến mất hoặc chi phí tăng vô ích, thu hẹp thay đổi.

- Dùng phép kiểm nhỏ nhất cho từng thay đổi và một lượt kiểm độc lập theo quy định dự án. Ưu tiên replay báo cáo, fixture nhỏ có sẵn và so sánh prompt đã render. Tái dùng bằng chứng còn hiệu lực. Sau sửa chỉ chạy lại phần bị ảnh hưởng hoặc bắt buộc.
- Không quota 80 test, không chạy hàng chục phiên model, không stress test, không E2E diện rộng, không nhân bản repo hoặc tạo nhiều worktree giả. Giữ kiểm tra bắt buộc của dự án, dùng đúng base và ghi rõ nếu runner tự mở rộng. Thu dọn dữ liệu thử do nhiệm vụ tạo.
- Nghiệm thu khi ca bàn giao thực được sửa, dữ liệu báo cáo không phải khai lại khi xác thực được, quyền không bị yếu đi, wave và merge không báo xanh sai, agent không phải nhớ thêm lệnh. Đánh dấu riêng phần chưa kiểm chứng. Nếu chưa có số đo token thực, không công bố mức tiết kiệm hay bật mặc định tối ưu thử nghiệm thiếu bằng chứng.

## 5. Phần hoãn và bàn giao

Hoãn YAML DAG, bee flow, kho checkpoint mới, năm file policy bắt buộc, adapter schema riêng từng provider, mở rộng schema tùy ý, quy tắc tự động retry và thay đổi gate_bypass hoặc cross_project_allow. Chỉ xét lại khi ca thật chứng minh còn vấn đề sau khi tận dụng cơ chế hiện hữu. Không thay đổi cấu hình máy cá nhân trong đợt này.

Leader trả nhánh, base, HEAD, quyết định Hat, phạm vi đã làm theo A–D, ví dụ trước/sau, số đo và giới hạn, kiểm tra đã chạy, phần hoãn có lý do và trạng thái worktree. Không tự mở việc mới.

**Căn cứ** — PRD v3.6, hai lượt tư vấn về thiết kế của Fable (job-1798774977242-1669-1 và job-1798776809037-2237-1), [Thần chú Markdown](https://vhlam.com/than-chu), [Archon](https://github.com/coleam00/Archon) và [Code execution with MCP](https://www.anthropic.com/engineering/code-execution-with-mcp).

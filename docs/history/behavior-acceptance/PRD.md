> Newer rule for section 3.1: `docs/history/feature-map-dev/PRD.md`.

# PRD Beehive v2 | Nghiệm thu theo hành vi người dùng

**Ngày 25/12/2026 · Bản đề xuất để giao Leader Beehive · Phạm vi từng dự án**

> **Chỉ đạo cho Leader Beehive**
>
> Đổi luồng mặc định của Beehive từ viết test cho từng hàm sang chứng minh kết quả người dùng cần. Bỏ hai tầng Unit Test truyền thống và Integration Test thông thường. Dùng E2E làm bằng chứng chính. Chỉ thêm Contract Integration Test cho nghiệp vụ quan trọng, phức tạp, có đầu vào và đầu ra rõ ràng. Tách người viết code khỏi người xác minh. Mọi thay đổi hành vi khi phát hành phải có cách tắt, số liệu theo dõi và cảnh báo.
>
> Bắt đầu bằng một luồng thật của Beehive. Hãy chứng minh hệ thống phát hiện được cả trường hợp agent báo hoàn thành sai. Báo cáo kết quả trước khi chuyển CI của từng dự án. Không xóa hàng loạt test cũ.

## 1. Quyết định sản phẩm

Người giao việc cần biết **đã làm được việc gì, bằng chứng nằm ở đâu và còn rủi ro gì**. Ví dụ, nếu yêu cầu là “chạy lại một tác vụ bị gián đoạn”, bằng chứng cần cho thấy tác vụ tiếp tục được và chỉ tạo một kết quả. Số hàm được gọi hay tỷ lệ dòng code đã chạy không trả lời được câu hỏi này.

| Thành phần | Chính sách đích sau khi dự án chuyển đổi |
|---|---|
| Unit Test truyền thống | Bỏ khỏi hướng dẫn sinh test, mẫu giao việc và điều kiện chặn merge. Không yêu cầu test riêng cho từng hàm, class hoặc nhánh code. |
| Integration Test thông thường | Bỏ các bộ test chỉ kiểm tra cách module nội bộ gọi nhau, thứ tự gọi hàm hoặc tương tác với mock. |
| E2E | Bắt buộc với thay đổi hành vi có thể quan sát từ bên ngoài. Chạy đúng đường sử dụng qua web, CLI, API, bot hoặc worker. |
| Contract Integration Test | Chỉ dùng tại ranh giới nghiệp vụ đáp ứng đủ ba điều kiện ở mục 3. |
| Kiểm tra tự động khác | Giữ build, kiểm tra kiểu dữ liệu, lint, quy tắc kiến trúc, an toàn và CI bắt buộc còn hiệu lực. Bỏ ngưỡng code coverage khỏi quyết định nghiệm thu khi chuyển đổi xong. |
| Phát hành an toàn | Tách quyết định đưa lên production khỏi kết quả kiểm thử. Kiểm tra khả năng tắt tính năng và xử lý dữ liệu đã ghi. |

Phạm vi bao gồm quy tắc cho agent, mẫu kế hoạch, bộ chạy xác minh, CI, báo cáo và quy trình phát hành. Bản này bổ sung PRD Beehive ngày 18/12/2026, chủ yếu cho BEE-01, 02, 03, 05, 08 và 09. Tên vai trò mô tả trách nhiệm. Leader đối chiếu với phiên bản đang chạy trước khi sửa. Tận dụng cell, worktree, runner và báo cáo hiện có. Không yêu cầu thêm dịch vụ, giao diện hay lịch chạy riêng.

## 2. Luồng một nhiệm vụ

| Bước | Chịu trách nhiệm | Đầu ra bắt buộc |
|---|---|---|
| 1. Chốt yêu cầu | Leader hoặc Cap | Ghi mục tiêu gốc, phạm vi, phiên bản tiêu chí và kết quả quan sát được cho từng mã tiêu chí. Làm rõ điểm mâu thuẫn trước khi code. |
| 2. Lập kế hoạch xác minh | Verifier độc lập | Từ yêu cầu gốc, chọn hành trình E2E, tình huống sai dễ lọt, dữ liệu thử và contract cần thiết. Lưu kỳ vọng trước khi xem bản triển khai. |
| 3. Thực hiện | Coding Agent | Giao thay đổi trong worktree, SHA hoặc mã bản dựng, cách khởi chạy và rủi ro còn lại. Có thể tự chạy thử. Không được tự cấp kết quả verified. |
| 4. Kiểm chứng | Verifier và runner | Dựng đúng phiên bản trong môi trường sạch. Chạy kế hoạch, đối chiếu kết quả thực tế và thu bằng chứng cho từng tiêu chí. |
| 5. Ra quyết định | Cap | Đọc kết quả từ runner tin cậy, kiểm tra CI và phiên bản. Trả về verified, rejected hoặc unverified theo mục 4. |
| 6. Nghiệm thu và phát hành | Người có quyền theo dự án | Hoàn tất UAT nếu có. Kiểm tra điều kiện phát hành, mở dần tính năng, theo dõi và ghi quyết định giữ hay hoàn tác. |

**Khi kết quả sai:** Verifier gửi mã tiêu chí, cách tái hiện, kỳ vọng, thực tế và bằng chứng cho Coding Agent. Sau khi sửa, chạy lại ca lỗi và các hành trình chịu ảnh hưởng trên SHA mới. Hết ngân sách thì giữ trạng thái chưa đạt, báo Leader.

**Khi yêu cầu thay đổi:** Leader ghi lý do và người duyệt, tăng phiên bản tiêu chí, lập lại kế hoạch cho phần bị ảnh hưởng. Không sửa kỳ vọng sau khi thấy code để làm test xanh. Nếu chính bộ kiểm thử sai, Verifier sửa có lịch sử đối chiếu và chạy lại.

**Khi thiếu môi trường:** ghi rõ dữ liệu, dịch vụ hoặc quyền còn thiếu. Không tự thay phần cần nghiệm thu bằng mock rồi báo đạt. Verifier có thể là một phiên agent độc lập với ngữ cảnh mới. Không bắt buộc mua hay dùng model khác.

## 3. Chọn đúng loại kiểm thử

### 3.1. E2E là mặc định

Mỗi tiêu chí quan trọng phải có một kết quả kiểm tra được từ phía người dùng hoặc hệ thống tiêu thụ. Một hành trình có thể chứng minh nhiều tiêu chí. Chọn thêm ca thất bại theo hậu quả thực tế, chẳng hạn gửi trùng, mất dữ liệu hoặc thao tác sai quyền.

| Dạng thay đổi | Cách kiểm chứng |
|---|---|
| Web | Đăng nhập bằng quyền phù hợp, thao tác trên giao diện, tải lại và đọc kết quả đã lưu. Ảnh chụp nút “Thành công” riêng lẻ chưa đủ. |
| API, CLI hoặc worker | Gọi qua giao diện công khai hoặc đưa sự kiện vào hàng đợi thử. Kiểm tra kết quả bên ngoài, trạng thái sau khi chạy và số tác động thực tế. |
| Sửa bug | Tái hiện trên bản lỗi khi có thể, lưu bằng chứng thất bại, chạy lại cùng tình huống trên bản sửa. Gắn mã nhận diện lỗi để theo dõi tái diễn. Nếu không tái hiện được, ghi rõ giới hạn và phần chưa chứng minh. |
| Refactor giữ nguyên hành vi | Chạy lại hành trình có sẵn chịu ảnh hưởng. Không sinh test mới chỉ vì tách thêm class. |
| Tài liệu, nghiên cứu, kế hoạch | Xác minh tài liệu bàn giao, nguồn và tiêu chí nội dung. Ghi lý do E2E không áp dụng ngay từ bước lập kế hoạch. |

Chạy các hành trình bị ảnh hưởng trên từng thay đổi. Trước phát hành, chạy nhóm hành trình cốt lõi của dự án trên đúng bản định phát hành. Nếu chưa xác định được phạm vi tác động, chạy toàn bộ nhóm cốt lõi. Dùng dữ liệu riêng cho từng lượt. Với dịch vụ ngoài, ưu tiên sandbox thật. Ghi rõ ranh giới giả lập và phần chưa kiểm chứng.

### 3.2. Khi nào thêm Contract Integration Test?

Chỉ thêm khi **đồng thời** thỏa mãn ba điều kiện sau.

1. Sai kết quả gây hậu quả đáng kể cho người dùng, dữ liệu hoặc quyết định của hệ thống.
2. Nghiệp vụ có nhiều quy tắc, trạng thái hoặc tổ hợp khó kiểm tra hết qua E2E.
3. Có giao diện ổn định với đầu vào, đầu ra, lỗi và tác động phụ có thể mô tả độc lập với code.

Ví dụ phù hợp là quyết định chấp nhận bằng chứng từ runner khi có kết quả cũ, trùng hoặc đến muộn. Kiểm tra đầu vào và quyết định trả ra qua giao diện thật. Không kiểm tra tên hàm nội bộ, số lần gọi repository hoặc thứ tự gọi service. Không đổi nhãn test nội bộ thành contract để giữ nguyên bộ test cũ.

## 4. Quy tắc nghiệm thu và bằng chứng

Mỗi lượt lưu mã yêu cầu, dự án, task, phiên bản tiêu chí, SHA hoặc mã bản dựng, môi trường, mã lượt chạy, nguồn thực thi, thời điểm và kết quả CI. Mỗi tiêu chí có kỳ vọng, thực tế, kết luận, tham chiếu bằng chứng và phần còn thiếu. Che thông tin nhạy cảm trong log, ảnh và dữ liệu thử.

| Tình huống | Quyết định của Cap |
|---|---|
| Có lỗi xác nhận được trên đúng phiên bản, hành vi sai hoặc CI bắt buộc báo lỗi trên bản đó | **rejected**. Trả lại để sửa và dẫn tới bằng chứng lỗi. |
| Thiếu bằng chứng, sai SHA, sai phiên bản tiêu chí, chỉ có lời tự khai, thiếu CI, CI bị hủy, môi trường lỗi hoặc không chạy được ca bắt buộc | **unverified**. Chưa cho qua. Ghi đúng nguyên nhân và bước cần làm tiếp. |
| Mọi tiêu chí bắt buộc đều đạt trên đúng phiên bản, bằng chứng hợp lệ, các kiểm tra bắt buộc đạt và không còn lỗi chặn theo quy định dự án | **verified**. Chuyển sang bước phê duyệt tương ứng. |

Nếu vừa có lỗi đã xác nhận vừa thiếu bằng chứng, ưu tiên rejected và liệt kê cả hai. Test bị bỏ qua hoặc chạy 0 ca ngoài kế hoạch không được tính là đạt. Nếu một ca lúc đạt lúc lỗi trên cùng bản dựng, lưu cả hai lần và điều tra trước khi cho qua. Không chạy lặp đến khi xanh rồi bỏ lịch sử.

Chỉ nhận bằng chứng từ runner đã đăng ký hoặc từ lượt chạy lại độc lập của Cap. Verifier đọc tiêu chí từ bản đã chốt ngoài quyền sửa của Coding Agent. Kết quả đến muộn của SHA cũ chỉ được lưu vào lịch sử. Hai sự kiện cùng mã lượt chạy và tiêu chí chỉ được tính một lần.

Giữ định dạng JSON v1 đã thống nhất với Waggledance (WD) nếu đang dùng. Đối chiếu tên trường thực tế trước khi mở rộng. Tách trạng thái thực thi, kết quả kiểm chứng, quyết định UAT và trạng thái phát hành. WD nhận kết quả theo từng dự án. Trạng thái done của worker không đủ để tự đóng mục tiêu.

## 5. Bài thử đầu tiên cho chính Beehive

**Yêu cầu mẫu:** Là người giao việc, tôi muốn Beehive chỉ xác nhận bản sửa hiện tại khi có đủ bằng chứng của chính bản đó, kể cả khi worker báo xong sớm hoặc CI trả kết quả sai thứ tự.

**Thiết lập:** Tạo một task thử trong dự án cách ly. Dùng hai bản A và B cùng task. Tiêu chí của task là khi tiếp tục tác vụ bị gián đoạn, hệ thống chỉ tạo một kết quả. A đạt. B cố ý tạo hai kết quả. Dùng giao diện giao việc và nhận kết quả thật của dự án. Không phát hành hai bản thử này.

| Mã | Thao tác | Kết quả phải quan sát được |
|---|---|---|
| E01 | Giao bản A, chạy đủ kiểm tra, mở lại báo cáo từ phía người giao việc | A được verified. Mỗi tiêu chí có bằng chứng mở được. Nếu cần UAT thì vẫn chờ duyệt. |
| E02 | Chuyển task sang B, để worker báo done và đẩy lại kết quả xanh của A khi B chưa có kết quả | B vẫn unverified. Báo cáo chỉ rõ bằng chứng thuộc A. Không mở quyền phát hành B. |
| E03 | Chạy hành trình thật trên B có lỗi, giữ các kiểm tra kỹ thuật khác xanh | B bị rejected. Báo cáo chỉ ra hành vi sai, kỳ vọng và cách tái hiện. |
| E04 | Sửa thành C và chạy lại. Sau đó gửi lại sự kiện cũ của B hai lần | C chỉ verified sau khi có đủ bằng chứng mới. B không ghi đè C. Lỗi cũ không bị tính thêm hai lần. |
| E05 | Cho runner bỏ qua ca bắt buộc hoặc trả kết quả 0 ca với exit code 0 | Không xác nhận đạt. Báo cáo nêu chính xác tiêu chí chưa chạy. |
| E06 | Tắt chính sách mới ở dự án thử và chạy lại một task | Chính sách trước đó hoạt động trở lại. Lịch sử kiểm chứng và các kiểm tra bắt buộc còn nguyên. |

**Contract đề xuất cho bài thử:** giao diện nhận bằng chứng và trả quyết định nghiệm thu. Bổ sung các tổ hợp khó dựng qua E2E như đúng SHA nhưng sai phiên bản tiêu chí, nguồn chưa đăng ký, kết quả vừa thiếu vừa có lỗi, hoặc trùng mã lượt chạy. Chỉ thực hiện nếu giao diện này tồn tại ổn định. Không tạo một bộ test thứ hai sao chép toàn bộ E01–E06.

### Mẫu báo cáo gửi người giao việc

> **Done** — Worker đã bàn giao bản B. Cap kết luận **rejected**. Chưa phát hành.
>
> **Proof** — E03 yêu cầu tác vụ chỉ tạo một kết quả. Sau khi tiếp tục tác vụ, hệ thống tạo hai kết quả. Đính kèm mã lượt chạy, bản ghi trước và sau, cùng liên kết báo cáo CI của B.
>
> **Left** — Sửa lỗi tạo trùng rồi chạy lại E03 và các hành trình liên quan trên bản mới.
>
> **Where** — Ghi dự án, task, SHA, môi trường thử và đường dẫn bằng chứng thật.

Đây là minh họa cách báo lỗi, chưa phải kết quả chạy trên Beehive.

## 6. Phát hành an toàn

Trước khi mở tính năng, người phụ trách release ghi cách bật/tắt, nhóm dùng thử, chỉ số, ngưỡng cảnh báo, thời gian quan sát, người nhận cảnh báo và cách khôi phục. Với thay đổi không thể đặt sau feature flag, cần cơ chế tương đương đã thử như quay lại bản dựng trước. Không tự cấp quyền deploy cho agent.

| Thời điểm | Điều kiện và hành động |
|---|---|
| Trước khi bật | Thử cả trạng thái bật và tắt trong môi trường cách ly. Xác nhận tắt xong luồng cũ vẫn dùng được. Với thay đổi dữ liệu, thử cách khôi phục hoặc bù dữ liệu trước. |
| Khi mở giới hạn | Chỉ mở cho dự án thử. Theo dõi số lần xác nhận sai, số lần chặn nhầm, thời gian xác minh và lỗi runner. So với cùng nhóm tác vụ ở chế độ cũ. |
| Khi phát hiện sai | Chỉ một lần xác nhận sai đã được chứng minh hoặc cho qua CI bắt buộc đang lỗi là đủ để dừng mở rộng. Tắt chính sách mới, giữ log, rà lại các task liên quan và báo người phụ trách. |
| Sau khi tắt | Xác minh lại luồng cũ. Thu hồi kết luận sai, đưa task cần kiểm tra lại về trạng thái chưa xác minh và xử lý riêng dữ liệu đã ghi. Feature flag không tự hoàn tác dữ liệu. |

## 7. Chuyển đổi CI và test cũ

Áp dụng theo từng repository. Đề xuất dùng hai chế độ **quan sát** và **áp dụng** bằng cấu hình dự án hiện có. Chế độ quan sát ghi chênh lệch, chưa thay đổi quyền merge. Chế độ áp dụng dùng chính sách mới để quyết định.

1. **Đo hiện trạng.** Liệt kê hướng dẫn agent, mẫu task, lệnh runner, job CI, yêu cầu bảo vệ nhánh và báo cáo còn phụ thuộc vào hai tầng cũ. Ghi số liệu gốc hoặc “chưa đo”. Tìm lỗi thực tế từng được các test đó phát hiện.
2. **Lập bảng chuyển đổi.** Mỗi nhóm test có tên, hành vi đang bảo vệ, mức rủi ro, đích chuyển, bằng chứng thay thế và người phụ trách. Test thuần nội bộ, trùng lặp và không bảo vệ hành vi riêng có thể đề xuất bỏ. Chuyển hành trình người dùng sang E2E. Chuyển quy tắc nghiệp vụ đủ điều kiện sang contract. Tạm giữ nhóm chưa rõ tác động trong CI cũ cho đến khi phân loại xong.
3. **Chạy quan sát.** Thử trên Beehive trước, sau đó trên một dự án ứng dụng có giao diện người dùng. Chạy hai chính sách trên cùng bản dựng và cùng dữ liệu. Điều tra mọi trường hợp chính sách mới cho qua mà bộ cũ bắt lỗi. Không dùng tỷ lệ test xanh làm chuẩn duy nhất.
4. **Chuyển điều kiện chặn.** Khi đạt mục 8 và được người có quyền của dự án duyệt, bật kiểm tra mới trước khi gỡ yêu cầu cũ. Đồng bộ CI, bảo vệ nhánh, mẫu giao việc, hướng dẫn agent và báo cáo. Thử lại trên nhánh sạch để tránh job bắt buộc bị treo hoặc có khoảng trống kiểm tra.
5. **Dọn test cũ.** Tách thay đổi xóa file thành bản sửa riêng có danh sách đối chiếu và cách phục hồi. Khi hoàn tất, dự án không còn hai tầng cũ trong luồng mặc định. Không tự áp dụng cho toàn bộ dự án khác.

Khi phát hiện bug sau phát hành, lưu tình huống người dùng gặp và mã nhận diện lỗi. Bổ sung một ca hồi quy tại E2E hoặc contract phù hợp. Chạy lại ca đó trước khi đóng lỗi. Tận dụng quy trình upkeep hiện có để phát hiện lỗi tái diễn.

## 8. Điều kiện nghiệm thu PRD

| Mã | Leader phải chứng minh | Điều kiện đạt |
|---|---|---|
| P0-01 | Giao một feature, một bug, một refactor và một task tài liệu bằng mẫu mới | Kế hoạch chọn đúng cách xác minh. Không yêu cầu tạo hai tầng test cũ hoặc đạt ngưỡng coverage. |
| P0-02 | Chạy E01–E06 trên bản dựng xác định và lưu kết quả từng ca | Cả sáu ca cho đúng quyết định mong đợi. Có bằng chứng từ runner, kể cả với ca cố ý gây lỗi. |
| P0-03 | Thử tự khai proof, thay tiêu chí sau khi code, CI lỗi hoặc bị hủy, thiếu quyền UAT | Không có trường hợp nào được vượt qua bước kiểm tra hoặc phê duyệt còn thiếu. |
| P0-04 | Phát lại lỗi nghiêm trọng đã biết trong phạm vi chuyển đổi | Phát hiện được từng lỗi đã chọn trên bản lỗi và xác nhận bản sửa. Hành vi quan trọng chưa có bằng chứng thay thế phải giữ lại kiểm tra cũ. |
| P0-05 | Chạy thử bật, cảnh báo, tắt và khôi phục | Có bằng chứng luồng cũ hoạt động lại, không mất lịch sử và không để kết luận sai tiếp tục có hiệu lực. |
| P0-06 | Kiểm tra thực tế sau chuyển CI trên từng dự án | Bản tốt qua, bản cố ý sai bị chặn, không còn job chờ hai tầng đã bỏ. Báo cáo phía WD đọc đúng kết quả nếu dự án dùng WD. |

**Chỉ số quyết định mở rộng.** Đo trên cùng bộ ca đã có kết quả kỳ vọng độc lập. Báo cả tử số và mẫu số. Tỷ lệ chấp nhận sai là số bản lỗi được verified chia số bản lỗi đã thử. Tỷ lệ chặn nhầm là số bản đúng không được verified chia số bản đúng đã thử. Tách riêng lỗi môi trường. Mẫu số bằng 0 phải ghi “chưa đo”.

Mục tiêu đề xuất cho thử nghiệm là **0 lần chấp nhận sai, 0 lần phát hành vi phạm CI và không tăng tỷ lệ chặn nhầm**. So sánh thêm trung vị và p95 thời gian từ lúc giao bản dựng đến lúc có kết luận, lượng token mỗi task và số ca cho kết quả không ổn định. Khi thời gian hoặc chi phí tăng, Leader phải giải thích nguyên nhân và đề xuất điều chỉnh trước khi nhân rộng. Sau phát hành, tiếp tục theo dõi lỗi lọt và lỗi tái diễn.

## 9. Thứ tự bàn giao cho Leader Beehive

- **Đợt 1 — Beehive.** Bàn giao bảng hiện trạng, mẫu giao việc mới, kế hoạch xác minh và báo cáo chạy thử E01–E06. Chưa gỡ CI cũ.
- **Đợt 2 — Dự án ứng dụng.** Chọn một hành trình web thật. Ví dụ, nhân viên nộp bài, CEO trả lại chỉnh sửa, nhân viên nộp lại và CEO duyệt. Kiểm tra đúng người, đúng phiên bản, trạng thái sau tải lại và lịch sử duyệt. Dùng tài khoản thử và chặn thông báo tới người dùng thật.
- **Đợt 3 — Chuyển đổi từng dự án.** Bàn giao bảng đối chiếu test cũ, kết quả P0-01 đến P0-05, số liệu so sánh và phương án hoàn tác để duyệt chuyển CI. Sau khi chuyển, chạy P0-06 rồi mới đề xuất mở rộng.

### Mẫu giao việc dùng ngay trong Beehive

```text
Mục tiêu người dùng và phạm vi
Dự án, task, bản yêu cầu và ngân sách
Tiêu chí AC-01 — Trong điều kiện … khi … thì quan sát được …
Tiêu chí AC-02 — Khi xảy ra lỗi … hệ thống phải … và không được …
Hành trình E2E, dữ liệu thử, cách đọc kết quả sau thao tác
Contract cần kiểm tra và lý do đáp ứng đủ ba điều kiện, hoặc không áp dụng
Người thực hiện, người xác minh độc lập và người duyệt nếu cần
Bằng chứng phải có cho từng AC, bản dựng, môi trường và CI
Cách tắt tính năng, chỉ số, ngưỡng cảnh báo, người xử lý và cách khôi phục
Kết quả trả về theo Done / Proof / Left / Where
```

---

**Cơ sở đề xuất.** [Bài viết của Evgenii Matsiuk trên X](https://x.com/e_matsyuk/status/2135801619799572710) theo ảnh người dùng cung cấp, phần “What stays alive” và sơ đồ kiểm thử. Đối chiếu PRD-BEEHIVE.md ngày 18/12/2026. Quy trình xác minh độc lập, các ca thử, điều kiện mở rộng và cách chuyển CI là đề xuất áp dụng cho Beehive. Chưa kiểm tra mã nguồn hoặc đo hiệu năng thực tế.
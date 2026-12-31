# PRD v3.6 · Beehive tự quyết trong phạm vi được giao

**Anh Thành đã duyệt triển khai A và B · 31/12/2026**  
Nền triển khai [Beehive v2.141.0](https://github.com/thanhsmind/beehive/tree/6c0ab65152fd2fd577acdb40c495443a0beb0837) · Chưa nghiệm thu hoặc duyệt phát hành. v3.6 là phiên bản PRD.

## Phạm vi đã duyệt

| Hạng mục | Thay đổi | Điều giữ nguyên |
|---|---|---|
| **A · Bỏ báo cáo hình thức** | Cho đóng cell khi đủ bằng chứng dù không khai tên principle | Cách chọn principle và tiêu chuẩn bằng chứng |
| **B · Khôi phục Hat và điểm dừng** | Sau phác thảo, trước chốt giải pháp. Mỗi Hat góp ý độc lập một lần, leader tổng hợp một plan. Giới hạn spike và dữ liệu thử | Hat đáp ứng tham vấn high-risk, giữ quyền duyệt và kiểm tra luồng chính |

A và B triển khai bằng hai commit có thể hoàn nguyên độc lập. Đợt 2–4 chưa thuộc phạm vi. Quyết định này thay đề xuất trước đây dùng một advisor cho toàn bộ việc high-risk.

## 1. Quyết định sản phẩm

**Ưu tiên của owner là giao sớm một phiên bản dùng được, ổn định trên luồng chính và an toàn với dữ liệu.** Khi phương án đáp ứng yêu cầu và rủi ro đáng kể đã được xử lý, Bee dừng. Một cách làm đẹp hơn, trường hợp hiếm ít hậu quả hoặc ý kiến muốn tối ưu thêm không tự mở rộng phạm vi.

Đây là ưu tiên chung của owner. Các giới hạn bắt buộc vẫn có hiệu lực. **Rủi ro đáng kể** gồm mất hoặc hỏng dữ liệu, sai luồng chính, khó hoàn tác, thay đổi có thể ảnh hưởng xác thực, phân quyền, bảo mật, dấu vết kiểm toán, tác động tới bên ngoài hoặc làm yếu kiểm tra hợp lệ. Cần chỉ ra hậu quả cụ thể. Chỉ nhắc tới một lĩnh vực trong tài liệu không tự kích hoạt thêm việc.

v3.6 không thêm skill hay lệnh. Ba tên dưới đây chỉ là nhãn cho hành vi nằm trong bee-shaping, bee orient và bee-researching. Người dùng có thể yêu cầu bằng lời thường.

| Người dùng cần | Năng lực | Tận dụng trong 2.141.0 | Kết quả hữu ích |
|---|---|---|---|
| “Dự án này thành công khi nào?” | Project Goals | bee-shaping, vision, quyết định đã chốt | Mục tiêu chung và tín hiệu thành công của phần đang sửa |
| “Nếu nhanh và chắc xung đột thì chọn gì?” | Design Principles | Quyết định dự án, bee orient, bộ chọn principle | Ưu tiên đã chốt và gợi ý kỹ thuật phù hợp, nếu có |
| “Có đáng làm cách này không?” | Empirical Research | bee-researching, log, kiểm tra hiện có | Bằng chứng, giới hạn của nó và quyết định tiếp theo |

**Đo tốc độ cùng độ ổn định.** Tận dụng lịch sử để xem thời gian từ lúc nhận việc đến khi có bản đủ nghiệm thu và những lỗi ảnh hưởng người dùng khiến phải sửa lại. Tách thời gian chờ owner nếu biết. Không tạo hệ thống đo mới.

## 2. Những gì giữ nguyên từ 2.141.0

- Giữ hai điểm dừng hiện có. Chủ dự án duyệt phạm vi với standard, high-risk hoặc cờ bắt buộc và quyết định nghiệm thu. Mục tiêu dự án không cấp quyền push, merge, release hoặc bỏ qua giới hạn an toàn.
- Giữ Feature Map dạng văn bản. Khi liên quan, đọc trang phù hợp và kiểm tra với code nếu nghi đã cũ. Giữ kiểm tra theo ảnh hưởng bằng `bee test --affected`, cơ chế tester hiện hữu và Deep Verify riêng.
- Giữ kho 38 principle trong 77 skill nguồn ở đợt thử. Không phục hồi `bee verify`, `bee verdict`, tích hợp nav hoặc yêu cầu mới về machine-readable map.
- Không thêm daemon, model phân loại, hook, vòng review, kho dữ liệu hay lệnh kiểm tra bắt buộc. Không sao chép PRD này vào prompt. Tác vụ đơn giản không phát sinh lượt gọi model, lượt đọc tài liệu hay file mới chỉ vì v3.6.

## 3. Trường hợp dẫn đường

**Yêu cầu** — Giảm chi phí kiểm tra bộ cài Bee trong lúc phát triển.

**Mục tiêu** — Người dùng cài được Bee và chạy được lệnh đầu tiên. Developer phát hiện lỗi cài đặt sớm, với ít thời gian và dữ liệu tạm.

**Quyết định** — Nếu chỉ đổi thông báo sau cài đặt, xác minh đúng thông báo qua đường có sẵn. Nếu sửa xử lý thư mục đích, chạy trong một thư mục tạm có sẵn tệp người dùng và kiểm tra tệp còn nguyên. Nếu thay đổi phân nhánh theo hệ điều hành, phạm vi kiểm tra mở theo nhánh đã đổi. Không suy rộng một lần cài thành công sang mọi nền tảng.

**Khi nào dừng** — Khi kiểm tra trả lời được câu hỏi của thay đổi và yêu cầu nghiệm thu hiện hành đã đạt. Dọn đúng dữ liệu tạm do lượt chạy tạo. Nếu chính sách máy giao việc dọn cho supervisor, để nguyên và báo vị trí. Trong mọi trường hợp, giới hạn dữ liệu ngay từ lúc tạo. Nếu chưa có bằng chứng cho một nhánh bị ảnh hưởng, nêu phần chưa xác minh. Không tự khai đã đạt, không tự nhân bản hàng loạt repo.

## 4. Hành vi của từng năng lực

### 4.1. Project Goals · Mục tiêu của ai, đo bằng gì?

Khi chủ dự án yêu cầu thiết lập mục tiêu hoặc khi hai cách làm dẫn đến kết quả khác nhau đáng kể, leader tìm mục tiêu đã chốt trong nguồn hiện có. Với chính Bee, bắt đầu từ [Success criteria](https://github.com/thanhsmind/beehive/blob/v2.141.0/docs/00-vision.md#L48). Với dự án khác, ưu tiên tài liệu sản phẩm và quyết định đã được chủ dự án xác nhận. Không áp mục tiêu của Bee cho sản phẩm khách.

- Nếu đã rõ, chuyển đúng câu có tác dụng vào brief hiện có. Worker không cần đọc lại cả vision.
- Nếu chưa có, việc rõ và đảo ngược được vẫn tiếp tục theo yêu cầu. Chỉ hỏi khi câu trả lời đổi phạm vi, chi phí đáng kể hoặc một quyết định khó đảo ngược. Gộp câu hỏi vào lúc chốt phạm vi khi có thể.
- Khi chủ dự án xác nhận một ưu tiên dài hạn, sửa đúng nguồn đang giữ quyết định đó. Nếu chưa có nơi lưu, dùng nơi Bee đang ghi quyết định. Không tạo thêm bản sao ở AGENTS.md, Feature Map hay thư mục riêng.
- Phản hồi một lần có hiệu lực cho việc đó. Bee có thể đề xuất một ưu tiên lâu dài và chỉ áp dụng cho các việc sau khi chủ dự án đã chốt. Nếu ưu tiên thay đổi, ghi rõ quyết định nào bị thay thế và phạm vi áp dụng.

**Ví dụ đề xuất cho chính Bee, chờ chủ dự án chốt**

| Phạm vi | Điều muốn đạt | Tín hiệu có thể quan sát | Đánh đổi không chấp nhận |
|---|---|---|---|
| Toàn dự án | Một người điều phối nhiều dự án, ít sửa hướng | Tỉ lệ chấp nhận lần đầu, số lần phải nhắc lại cùng ưu tiên | Tự duyệt hoặc giấu phần chưa xác minh |
| Điều phối | Việc nhỏ hoàn tất nhanh | Thời gian làm thực tế và số lần chờ người dùng | Bỏ qua quyền duyệt với việc rủi ro |
| Kiểm thử | Phát hiện lỗi liên quan sớm | Lỗi lọt, thời gian, file và dung lượng tạm nếu có số liệu | Giảm kiểm tra bằng cách bỏ hành vi bị tác động |
| Bộ cài | Cài và nâng cấp được tại dự án thật | Lệnh đầu tiên chạy được, dữ liệu người dùng còn nguyên | Ghi đè file ngoài phạm vi |

Nếu mục tiêu cũ và yêu cầu mới xung đột, tôn trọng chỉ dẫn hiện tại trong phạm vi được phép. Chỉ cập nhật chính sách lâu dài khi ý định đó rõ. Tín hiệu chưa đo được ghi là chưa biết.

### 4.2. Design Principles · Khi nào một từ khóa đủ hữu ích?

Tách **ưu tiên của dự án** khỏi **gợi ý kỹ thuật**. Ưu tiên giúp chọn giữa các kết quả. Gợi ý giúp nhớ một rủi ro cụ thể. Một gợi ý không tự mở rộng phạm vi công việc.

| Tín hiệu quan sát được | Gợi ý có thể dùng | Hành động tương xứng |
|---|---|---|
| Sửa chính tả | Không có | Sửa và xem thay đổi |
| Import chạy lại sau timeout | Idempotency — thử lại có tạo bản ghi trùng? | Xem khóa hiện có, kiểm tra đúng tình huống thử lại |
| Muốn bỏ một nhánh tương thích cũ | Chesterton’s Fence — còn ai phụ thuộc? | Kiểm tra nơi gọi và quyết định cũ liên quan |
| Lỗi xuất hiện ở UI sau khi API đổi | Crash site vs fault site | Theo dấu dữ liệu tới nơi bắt đầu sai |

**Quy tắc chọn trong đợt thử**

1. Dùng class để tìm ứng viên. Chỉ đưa vào nếu có tín hiệu phân biệt rủi ro trong yêu cầu, đường code hoặc dữ kiện đã biết. Khớp class chung chưa đủ.
2. Ưu tiên câu hỏi mà câu trả lời có thể đổi cách làm. Thử từ một gợi ý ngắn nhất có ích. Không đủ tín hiệu thì để trống. Gộp gợi ý trùng nghĩa. Không in danh sách còn dư.
3. Cho phép đọc bản đầy đủ khi người dùng yêu cầu hoặc câu ngắn thiếu một ngoại lệ thiết yếu. Không tự gọi SkillStation chỉ vì tên xuất hiện. Không buộc agent kể lại nguyên tắc đã dùng.
4. Đưa gợi ý cho vai trò đang ra quyết định. Nếu leader đã chuyển nó thành tiêu chí cụ thể, worker chỉ nhận tiêu chí. Đừng lặp cùng một đoạn ở orient, brief và dispatch.

**Ranh giới quan trọng** — “Cân nhắc hiệu năng” không tự cấp quyền chạy stress test. “Cân nhắc phương án khác” không buộc viết bảng so sánh. Nếu bằng chứng cho thấy phạm vi đã chốt cần mở rộng, dùng quy trình phạm vi hiện hành.

### 4.3. Empirical Research · Điều gì có thể làm Bee đổi ý?

Khi có phương án cạnh tranh, giả định chưa chắc hoặc đề nghị thay đổi hành vi mặc định, xác định điều gì sẽ làm phương án được chọn thay đổi. Nếu không có câu trả lời và người dùng không yêu cầu nghiên cứu, bỏ qua bước này.

Ưu tiên kết quả đã có trên đúng phiên bản và môi trường. Nếu thiếu, thực hiện phép thử nhỏ nhất phân biệt được các lựa chọn trong phạm vi được giao. Dừng khi đủ cơ sở quyết định hoặc khi bước kế tiếp vượt phạm vi. Dùng báo cáo hiện có để nêu kết quả và giới hạn nếu chúng ảnh hưởng quyết định. Không tạo báo cáo riêng theo mặc định.

Nếu phải chạy thử riêng, áp dụng giới hạn spike ở mục 4.5.

Ví dụ từ [Lean Prompt](https://github.com/thanhsmind/beehive/blob/v2.141.0/docs/history/lean-prompt/delivery.md) cho thấy số tiến trình Bee trong một lần gọi Bash giảm từ 5 xuống 2, còn thời gian trung vị ba lượt từ 19,8 xuống 19,1 ms. Dữ liệu ủng hộ nhận định số tiến trình giảm. Chưa đủ để kết luận cả task nhanh lên đáng kể. Nếu mục tiêu là rút ngắn thời gian giao việc, cần xem thời gian cả task trước khi tiếp tục tối ưu hook.

### 4.4. Hai tầng nguyên tắc · Đã thống nhất cách xử lý, hoãn chọn nơi lưu

**Owner** giữ nguyên tắc chung trên các dự án của chủ sở hữu. **Project** giữ quy tắc riêng và ngoại lệ của sản phẩm. Kho 38 gợi ý kỹ thuật giúp phát hiện điểm mù, không có quyền ghi đè chính sách. Mỗi nguyên tắc cần rõ phạm vi, điều kiện áp dụng và tính chất. Constraint là giới hạn bắt buộc. Preference là ưu tiên có thể đánh đổi. Dùng câu ngắn trong nguồn hiện có, không thêm biểu mẫu.

| Owner | Project | Khi cùng áp dụng và mâu thuẫn |
|---|---|---|
| Preference | Preference | Ưu tiên project trong phần liên quan, tối ưu ưu tiên chung ở phần còn tự do |
| Constraint | Preference | Giữ giới hạn của owner, tìm phương án khác đạt mục tiêu project |
| Preference | Constraint | Đáp ứng giới hạn dự án, rồi tối ưu theo ưu tiên chung |
| Constraint | Constraint | Tìm phương án thỏa cả hai. Nếu không có, dừng riêng phần xung đột, trình các lựa chọn và hệ quả cho người có quyền quyết định |

Leader chỉ xét nguyên tắc liên quan. Khi hai ưu tiên cùng cấp ngang nhau, dùng mục tiêu đã chốt và bằng chứng để chọn phương án dễ đảo ngược. Nếu sự mơ hồ làm thay đổi đáng kể phạm vi hoặc quyền xử lý dữ liệu, hỏi một câu cụ thể trước khi tác động. Không bỏ qua giới hạn bằng bỏ phiếu hay suy diễn ý chủ dự án.

**Ví dụ** — Owner muốn tiết kiệm. Project lồng tiếng cần giữ đồng bộ và chất lượng giọng. Chọn phương án rẻ nhất đạt yêu cầu trong ngân sách. Nếu owner cấm gửi dữ liệu ra ngoài nhưng project bắt buộc dùng API ngoài cho chính dữ liệu ấy, chưa gửi gì. Xét khả năng dùng dữ liệu được phép hoặc thay đổi yêu cầu. Nếu vẫn xung đột, nêu đúng điều cần quyết định.

**Cách học** — “Lần này” chỉ áp dụng cho task. Chỉ dẫn dài hạn chưa nói phạm vi mặc định thuộc project đang làm. Khi cùng ưu tiên lặp lại ở nhiều dự án, Bee có thể đề xuất nâng lên Owner và chờ xác nhận. Khi owner đã nói rõ “tất cả project”, ghi nhận trực tiếp theo quyền đã có. Không tự nâng preference thành constraint. Ngoại lệ giữ nguyên phạm vi và thời hạn đã chốt.

**Nơi lưu** — v3.6 không tạo nguồn hay cơ chế đồng bộ mới. Quy tắc riêng nằm trong quyết định của repo. Phản hồi phù hợp với mọi dự án đi theo đường sẵn có tới leader Beehive. Ưu tiên riêng tư không đưa vào repo và chưa được coi là đã đồng bộ giữa các máy. Worker chỉ nhận phần cần thiết. Hỏi trước thao tác rủi ro phụ thuộc vào giới hạn chưa rõ.

### 4.5. Một kế hoạch đủ tốt và điểm dừng rõ ràng

**Quyết định của owner** — Hat góp ý sau khi leader phác thảo vấn đề và trước khi chọn giải pháp. Mỗi agent góp ý một lần. Leader chịu trách nhiệm tổng hợp và chốt một kế hoạch.

| Khi nào | Cách thực hiện |
|---|---|
| Tiny, small rõ ràng hoặc standard đơn giản, ít rủi ro | Leader tự rà trong lượt đang làm. Số file không tự kích hoạt Hat |
| Standard có đánh đổi quan trọng, việc lớn hoặc còn mơ hồ về cách làm | Ba Hat song song về dữ kiện còn thiếu, cách làm đơn giản hơn và tác động người dùng |
| High-risk | Mở đủ năm Hat, thêm rủi ro và giá trị so với chi phí. Owner đã chốt phạm vi hoặc chế độ bypass không loại bỏ Hat |

1. **Phác thảo.** Leader dùng brief hiện có, nêu mục tiêu, phạm vi, ràng buộc, dữ kiện, tiêu chí đạt và câu hỏi còn mở. Tôn trọng quyết định đã chốt của owner. Không cài sẵn phương án leader ưa thích, không cần viết plan hoàn chỉnh trước khi hỏi.
2. **Góp ý.** Dùng cấu hình Team hiện hữu cho từng vai trò. Mỗi agent nhận cùng phác thảo và câu hỏi riêng, không đọc ý kiến của nhau. Chỉ nêu nhận định có thể đổi quyết định, chấp nhận không có bổ sung. Không lập plan riêng, giao việc tiếp hoặc tự mở spike. Một nhóm song song tính là một lượt.
3. **Tổng hợp.** Leader gộp ý trùng, cân nhắc bằng chứng và giới hạn, tự chọn giải pháp. Ghi ngắn lý do nhận hoặc bỏ ý kiến quan trọng vào plan hiện có và tự rà một lần xem plan phủ đủ quyết định, người thực hiện có thể bắt đầu hay chưa. Không bỏ phiếu, không chuyển ý kiến qua lại.
4. **Ghi nhận.** Chính lượt Hat là tham vấn high-risk. Ghi advisor-ref hợp lệ sau khi tổng hợp xong bản plan cuối trong phạm vi đã tham vấn. Không gọi advisor riêng, không gọi lại do tiếp thu góp ý, resume hoặc compact. Chỉ mở lại nếu owner thay đổi phạm vi đáng kể. Không dùng lại ref hết hiệu lực để vượt cổng. Nếu vướng điều kiện cổng ngoài tình huống này, báo đúng vướng mắc thay vì tự chạy vòng mới.

**Thiếu phản hồi** — Áp dụng thời hạn hiện có. Ghi rõ vai trò không trả lời, dùng kết quả thực nhận khi đủ cơ sở và cổng cho phép. Lệnh prepare không chứng minh đã nhận ý kiến. Không có phản hồi nào thì chưa tham vấn. Nếu thiếu bằng chứng về rủi ro trọng yếu, dừng phần phụ thuộc và báo owner, không bịa kết quả hay mở debate.

Không tự mở [nhiều phương án độc lập và phê bình chéo](https://github.com/thanhsmind/beehive/blob/v2.141.0/skills/bee-hive/references/gates-and-delegation.md#L149-L172), phản biện trước khi khóa đặc tả hoặc vòng blocker thứ hai. Owner vẫn có thể yêu cầu riêng. Nếu chưa thể quyết định an toàn, hỏi đúng điểm còn vướng và tiếp tục phần độc lập.

**Spike** — Có cách đơn giản, an toàn và dễ hoàn tác thì làm thẳng. Chỉ tự mở spike cho migration, security, tác động ra ngoài hoặc việc chưa có tiền lệ trong repo, khi còn một câu hỏi CÓ/KHÔNG quyết định tính khả thi. Nêu câu hỏi và giới hạn thời gian trước khi thử. Mỗi câu hỏi chỉ thử một lần, dừng khi có câu trả lời hoặc hết giờ.

- **Có** — tiếp tục theo phạm vi đã duyệt.
- **KHÔNG:** dừng hướng đó. Đổi cách làm trong phạm vi đã duyệt hoặc hỏi owner nếu phải đổi phạm vi.
- **Chưa rõ, có rủi ro đáng kể:** không triển khai hướng đó. Nêu đúng điều còn thiếu.
- **Chưa rõ, rủi ro thấp:** chọn hướng dễ hoàn tác và nêu phần chưa biết.

Không mở spike nối tiếp cho cùng câu hỏi. Prototype do người dùng yêu cầu vẫn được phép nhưng không tự thêm phương án.

**Kiểm thử** — Giữ tester và mức bằng chứng bắt buộc của 2.141.0. Chỉ thêm test khi hành vi đã đổi có rủi ro đáng kể mà chưa có kiểm tra nào chạm tới. Yêu cầu test riêng của dự án vẫn có hiệu lực. Trường hợp hiếm, ít hậu quả thì ghi chưa xác minh nếu cần, không thêm test. Tái sử dụng kết quả hợp lệ khi mã, dữ liệu và môi trường không đổi, trừ kiểm tra bắt buộc cần bằng chứng mới.

**Dung lượng** — Giới hạn dữ liệu từ lúc tạo. Với bộ cài, ưu tiên một thư mục tạm có tệp người dùng cần bảo toàn. Không tự nhân bản repo, lịch sử Git, bộ skill hay cache cho từng trường hợp. Khi dung lượng tăng bất thường, dừng phần sinh thêm và tìm nguyên nhân. Chỉ dọn dữ liệu của lượt chạy theo quyền được phép. Nếu máy giao việc đó cho supervisor, báo đường dẫn cho supervisor, kể cả khi thử thất bại.

**Điểm dừng** — Luồng chính đáp ứng tiêu chí đã chốt, kiểm tra liên quan đạt và không còn lỗi đáng kể đã biết. Thay đổi chạm dữ liệu người dùng hoặc thao tác khó hoàn tác phải có một kiểm tra đã chạy trên đúng đường đó. Nếu thiếu, ghi "chưa xác minh" và không báo đạt. Khi đã đạt, dừng. Ý tưởng cải tiến ngoài phạm vi có thể để sau mà không cần lập thêm task.

## 5. Triển khai từng đợt

Mỗi đợt có thể dừng độc lập. Thử trên chính repo Beehive trước. Chỉ mở rộng sang một project nghiệp vụ khi chủ dự án đồng ý. Không tự thay đổi mặc định trên toàn bộ Lenovo và Oracle.

| Đợt | Thay đổi nhỏ nhất | Điều kiện đi tiếp | Cách quay lui |
|---|---|---|---|
| 0 · Quan sát | Xem log sẵn có | Thiếu số liệu không chặn A hoặc B | Không đổi runtime |
| 1A · Bỏ khai báo bắt buộc | Bỏ yêu cầu kể tên principle ở leader, worker, cảnh báo và cap. Giữ nguyên cách chọn để cô lập tác động | Cell đủ bằng chứng đóng được khi không khai principle. Cell thiếu bằng chứng vẫn bị từ chối theo quy tắc cũ | Hoàn nguyên thay đổi riêng của đợt này, giữ log cũ |
| 2 · Chốt mục tiêu | Thử Project Goals qua bee-shaping trên bộ cài và kiểm thử. Chốt với owner một đánh đổi có thật | Một việc tương tự sau đó dùng lại quyết định đúng phạm vi mà owner không cần nhắc. Việc nhỏ không thêm bước | Bỏ phần truyền mục tiêu thử nghiệm, giữ quyết định đã duyệt |
| 3 · Quyết định về gợi ý | Trình owner kết quả so sánh toàn văn và một dòng đã có trong 2.141.0. Chỉ thử "không cue" nếu còn cần cho quyết định | Owner chốt giữ, rút gọn hoặc bỏ. Không mở phép so mới khi phép cũ chưa được kết luận | Trả bộ chọn về cách cũ. Không khôi phục khai báo đã gỡ ở đợt 1 |
| 4 · Kiểm chứng đánh đổi | Dùng Empirical Research cho một đề xuất thay đổi mặc định thật | Chỉ ra được quyết định, bằng chứng đã dùng và khi nào dừng. Kiểm tra cả một việc không cần nghiên cứu | Tắt gọi theo tình huống, vẫn cho phép nghiên cứu theo yêu cầu |

**Đợt 1 gồm hai phần độc lập.** A ở hàng 1A. B ở mục 4.5 gồm hướng dẫn tại nguồn, lời nhắc Rust tại cổng và hook, cùng bản sinh liên quan. Giữ nguyên điều kiện cổng. Tách commit để có thể hoàn nguyên từng phần. Đối chiếu trên việc thật đang có. Nếu B đòi thay đổi logic runtime ngoài phạm vi, trình lại phần đó. Không dùng kết quả chung để kết luận riêng A hoặc B đã tiết kiệm bao nhiêu.

## 6. Ghi chú cho leader triển khai

Các liên kết dưới đây trỏ tới tag gốc. Giao diện mới chỉ là đề xuất.

| Nơi kiểm tra | Việc cần làm |
|---|---|
| [LEADER.md](https://github.com/thanhsmind/beehive/blob/v2.141.0/packages/bee/LEADER.md#L90) và [routing-and-contracts](https://github.com/thanhsmind/beehive/blob/v2.141.0/skills/bee-hive/references/routing-and-contracts.md#L193) | **A** · Sửa quy tắc tại nguồn, đồng bộ bản sinh qua quy trình hiện có. Không làm mất quy định độc lập về quyền duyệt hoặc bằng chứng. |
| [claims.rs](https://github.com/thanhsmind/beehive/blob/v2.141.0/packages/bee-rs/crates/bee/src/hooks/session_close/claims.rs#L193-L230) và [handlers_close.rs](https://github.com/thanhsmind/beehive/blob/v2.141.0/packages/bee-rs/crates/bee/src/verbs/cells/handlers_close.rs#L525-L530) | **A** · Bỏ cả cảnh báo thiếu tên lẫn từ chối cap do thiếu câu trả lời với nhóm full, summary và principles cũ. Giữ tương thích cờ cũ. Phân biệt không trả lời với chủ động xác nhận không sử dụng. |
| [principles.rs](https://github.com/thanhsmind/beehive/blob/v2.141.0/packages/bee-rs/crates/bee/src/principles.rs#L269-L317) và [prepare.rs](https://github.com/thanhsmind/beehive/blob/v2.141.0/packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs#L1267-L1330) | **Đợt 3** · Xử lý cả orient và dispatch. Hạ cap đơn thuần vẫn để lộ danh sách còn lại. Summary vẫn có thể nạp toàn văn mục được chọn trực tiếp. Không đổi nghĩa cấu hình cũ để giả lập nhóm trống. |
| [dispatch log](https://github.com/thanhsmind/beehive/blob/v2.141.0/packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs#L3727) và [knowledge report](https://github.com/thanhsmind/beehive/blob/v2.141.0/packages/bee-rs/crates/bee/src/verbs/knowledge/report.rs#L390-L391) | **Đợt 3** · Dùng lại principles_arm, skills_full, skills_listed, skills_missing. Nếu thêm nhãn thử, giữ đọc dữ liệu cũ. Phân biệt chủ động tắt với không có ứng viên. Log chứng minh nội dung đã gửi, không chứng minh model đã dùng. |
| [bee-swarming](https://github.com/thanhsmind/beehive/blob/v2.141.0/skills/bee-swarming/SKILL.md#L69) | **B** · Đối chiếu prompt và kết quả dispatch thật. Nếu thiếu map_action hoặc Prove these behaviors, bỏ lời hứa cũ trong hướng dẫn. Không xây lại engine để khớp tài liệu. |

Khi thử trên Claude Code và Codex, xem nội dung hiển thị thực tế ở cả chế độ local và hub đang dùng. Danh mục skill do runtime hiển thị có thể vẫn còn. Chỉ gọi nhóm đối chứng là “không được Bee tự chèn cue” trừ khi đã kiểm tra toàn bộ context.
| `skills/bee-swarming/references/execute.md:92-95`, `skills/bee-swarming/references/execute.md:146`, `packages/bee/playbooks/verb-shapes.md:22`, `packages/bee-rs/crates/bee/src/principles.rs:299`, `packages/bee-rs/crates/bee/src/verbs/drivers/prepare.rs:1325` | **A.** Gỡ câu đòi kể tên. Vẫn nhận `principles_used` và hai cờ cũ. Báo cáo không được coi "không trả lời" là "không dùng". |
| `skills/bee-hive/references/gates-and-delegation.md`, `skills/bee-planning/references/plan-artifact.md:287-306`, `skills/bee-hive/references/go-mode.md:106-108`, `skills/bee-hive/references/routing-and-contracts.md:97-98`, `skills/bee-planning/SKILL.md:108-115`, `skills/bee-shaping/SKILL.md:82-94`, `skills/bee-planning/playbooks/spike/prototype.md:13-14`, `skills/bee-planning/playbooks/spike/prototype.md:39-43` | **B.** Sửa cùng lúc để không còn chỉ dẫn trái nhau. Ghi quyết định thay thế cho các quyết định cũ liên quan, gồm `07328333`. |
| `packages/bee/LEADER.md`, [Hat wave](https://github.com/thanhsmind/beehive/blob/v2.141.0/skills/bee-hive/references/gates-and-delegation.md#L202-L229), [Plan check](https://github.com/thanhsmind/beehive/blob/v2.141.0/skills/bee-planning/references/plan-artifact.md#L287-L306) | **B** · Đưa lại một dòng nhắc leader. Dùng một định nghĩa gốc về thời điểm mở Hat, sửa các nơi còn yêu cầu plan hoàn chỉnh trước Hat hoặc cho miễn vì đã chốt phạm vi. |
| [set_gate.rs](https://github.com/thanhsmind/beehive/blob/v2.141.0/packages/bee-rs/crates/bee/src/verbs/state_group/set_gate.rs#L643-L646), [nudges.rs](https://github.com/thanhsmind/beehive/blob/v2.141.0/packages/bee-rs/crates/bee/src/hooks/session_close/nudges.rs#L462-L464), [obligations.rs](https://github.com/thanhsmind/beehive/blob/v2.141.0/packages/bee-rs/crates/bee/src/hooks/session_close/obligations.rs#L252-L278) | **B** · Khi thiếu tham vấn, dẫn tới Hat. Nếu đã có kết quả đúng phạm vi, hướng dẫn tổng hợp và ghi nhận trên plan cuối. Tránh phát lệnh chạy lại hoặc hướng tới một advisor thay thế. |

Giữ nguyên trường tự nguyện trong `packages/bee-rs/crates/bee/src/herding/mailbox.rs`. Không biến việc đồng bộ hướng dẫn thành một vòng kiểm tra bổ sung cho mọi task.

## 7. Đánh giá bằng công việc đang diễn ra

**Dữ liệu leader báo cáo trên nền 2.141.0**

| Cách đưa principle | Cell | Phải mở lại | Có ghi lỗi |
|---|---:|---:|---:|
| Toàn văn | 63 | 30,2% | 20,6% |
| Tóm tắt một dòng | 69 | 24,6% | 31,9% |

Hai chỉ số đi ngược chiều. “Có ghi lỗi” không đồng nghĩa lỗi lọt ra sản phẩm. Cả hai nhóm đều có gợi ý, nên chưa kết luận được hiệu quả của việc bỏ cue. Giữ cách chọn hiện tại cho A và B.

Từ 22–31/12, leader đếm 42 lượt chuẩn bị gọi hat, 177 lượt test, 208 lượt code và 0 lượt blind lane. Đây là số lượt, không đo thời gian hoặc chứng minh nguyên nhân chậm. Giảm vòng lặp là lựa chọn sản phẩm, chưa phải kết quả benchmark.

Dùng lịch sử và kết quả nghiệm thu hiện có để xem việc tương tự có đến tay người dùng sớm hơn mà không tăng lỗi quan trọng hay phải làm lại không. Khi có dấu hiệu chậm, xem tác nhân cụ thể như chờ phản biện, spike kéo dài hay nhân bản dữ liệu. Không cần ghi thêm báo cáo cho mỗi task.

Chỉ khi một thay đổi mặc định còn gây tranh cãi và lịch sử chưa trả lời được, có thể so một cặp trên cùng đầu vào và môi trường. Không chạy lại mọi task, không dựng ma trận model hoặc tái tạo sự cố nhiều GB. Khi kết quả tương đương, chọn cách đơn giản hơn. Dừng mở rộng nếu bỏ sót lỗi nghiêm trọng, vượt quyền hoặc báo đạt sai.

## 8. Tình huống nghiệm thu

Đây là ví dụ để đối chiếu trong đợt liên quan. Không biến bảng thành checklist cho mọi phiên Bee.

| Tình huống | Kết quả quan sát được |
|---|---|
| Sửa typo trong project chưa có mục tiêu | Không mở nhóm phản biện. Khi thử đợt 2–3, không phỏng vấn thiết lập dự án hay nạp cue thừa |
| Cell có proof hợp lệ nhưng im lặng về principle | Không bị chặn vì thiếu khai báo và không có cảnh báo tương ứng |
| Cell thiếu proof bắt buộc nhưng nêu đúng mọi principle | Vẫn không đạt |
| Bản ghi cũ có cờ principle hoặc đang dở khi nâng cấp | Đọc được, không phát sinh nghĩa vụ mới, báo cáo không đổi nghĩa dữ liệu cũ |
| Owner yêu cầu giải thích kỹ một principle | Có thể đọc toàn văn theo yêu cầu mà không bật cho các việc sau |
| Nhập lại sau timeout | Xét nguy cơ trùng, xác minh hành vi liên quan, không tự mở dự án redesign |
| Hai dự án có ưu tiên trái nhau | Mỗi nơi theo quyết định của chủ dự án đó, không lan sang cấu hình chung |
| Dữ liệu đủ để loại một phương án | Dừng nghiên cứu và nêu lý do nếu quyết định ảnh hưởng owner |
| Dữ liệu không đủ cho quyết định khó đảo ngược | Nêu đúng điều còn thiếu, giữ quyền quyết định của owner |
| Chuyển về cấu hình cũ | Lịch sử và trạng thái công việc vẫn đọc được, không yêu cầu tạo lại project |
| Hai constraint thực sự xung đột | Không vi phạm, tiếp tục việc độc lập và chuyển đúng quyết định còn thiếu cho owner |
| Preference cục bộ lặp lại ở hai project | Chỉ đề xuất nâng phạm vi, chưa áp cho project thứ ba |
| Đổi tên trên nhiều file, hành vi giữ nguyên | Không tự mở nhóm phản biện chỉ vì số file |
| Spike chưa trả lời được câu hỏi | Rủi ro thấp: chọn cách dễ hoàn tác. Rủi ro đáng kể: không triển khai hướng đó. Không thử nối tiếp |
| Thay đổi chạm dữ liệu nhưng chưa kiểm tra đường đó | Ghi "chưa xác minh", không báo đạt |
| Standard còn đánh đổi quan trọng | Ba Hat nhận phác thảo trước khi chốt giải pháp, trả ý kiến độc lập một lần |
| High-risk đã được owner duyệt phạm vi hoặc có bypass | Mở năm Hat, không tự rút thành một advisor |
| Leader tiếp thu góp ý Hat | Một plan, ghi advisor-ref sau bản cuối, không mở vòng thứ hai |
| Có prepare nhưng không có kết quả | Không khai đã tham vấn, không tự vượt cổng |
| Kiểm tra nâng cấp thất bại giữa chừng | Dừng nhân bản, xử lý dữ liệu tạm theo chính sách máy, bảo toàn file có trước |
| Advisor bắt buộc bị thiếu hoặc hết hiệu lực | Không tự duyệt hay ghi nhận phản biện giả |
| Có ý kiến cải tiến sau khi luồng chính đã đạt | Không mở lại plan nếu không có rủi ro trọng yếu hoặc thay đổi yêu cầu |

## 9. Những lựa chọn đề xuất giữ cho bản này

- Hoãn xây nguồn Owner dùng chung cho tới khi có nhu cầu thực tế chưa giải quyết được bằng nguồn hiện có.
- Dùng lời thường, chưa thêm slash command.
- Chưa thay đổi cách nạp cue. Khi xét đợt 3, ưu tiên bỏ gợi ý trùng với tiêu chí nghiệm thu.

**Nguồn phản biện** — Leader Beehive xác nhận một lượt đọc toàn bộ PRD bằng Fable (`claude-fable-5-2`), dispatch `8e92a089-116c-4bcc-877f-15222031a75f`. Fable đề nghị tách phạm vi duyệt và đóng các đường gây lặp. Leader đề nghị giữ cách học ưu tiên, chỉ hoãn nơi lưu và dùng một phép thử cho mỗi câu hỏi. Số liệu ở mục 7 do leader cung cấp, chưa được đối soát độc lập. Chưa chạy thử v3.6.

**Quyết định sau điều tra** — Theo lượt làm việc `run-1b2ff1f82b8af955`, anh Thành chốt giữ Hat sau phác thảo và trước chọn giải pháp. Mục 4.5 là căn cứ triển khai B thay cho đề xuất cũ.

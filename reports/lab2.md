# Lab 2 地址空间

- GitHub 账号 `HeliusW`
- 实验分支 `ch4`
- 实验环境 Docker、QEMU RISC-V 64
- RustSBI 版本 `RustSBI Prototyper 0.4.1（QEMU）`

## 1. 实现总结

我将 `sys_get_time` 改为按页表分段写回时间，处理跨页；`sys_trace` 翻译用户地址并检查读写权限，调用次数保存在任务控制块中，分发前更新。`mmap` 校验参数和映射冲突，分配页帧并建立用户映射；`munmap` 检查整个区间后解除映射、回收页帧，并保留两侧区域。

## 2. 地址空间简答题

以下问题按[第四章练习的问答作业](https://learningos.cn/rCore-Tutorial-Guide/chapter4/7exercise.html)整理。

### 2.1 SV39 页表项

1. SV39 页表项由哪些字段组成？各标志位有什么作用？

   63         54 53                    10 9      8 7              0
+------------+-----------------------+--------+----------------+
| 保留 10 位 |    物理页号 PPN 44 位  | RSW 2位 | D A G U X W R V |
+------------+-----------------------+--------+----------------+

### 2.2 缺页与页面管理策略

1. 哪些异常可能由缺页引起？

   InstructionPageFault(12)
   LoadPageFault(13)
   StorePageFault(15)


2. 缺页时，重要寄存器的值分别表示什么？

   scause 发生哪种异常 
   stval 访问哪个虚拟地址时出错
   sepc 哪条指令引起异常 保存该指令的起始虚拟地址

3. 首次访问才加载代码页的 Lazy 策略有什么好处？

   1.缩短启动等待时间
   2.节省物理内存
   3.避免无用的磁盘读取

4. 估算映射连续 10G 虚拟内存需要多少页表空间（写明单位和页大小，不计数据页）。

   20 MiB + 40 KiB + 4 KiB
   = 20 MiB + 44 KiB
   ≈ 20 MiB

5. Lazy `mmap` 在申请内存和处理缺页时分别做什么？

   调用mmap时 检查地址 长度 权限和区间冲突 然后记录申请区间及其访问权限 
   处理缺页时 读取stval得到出错的虚拟地址 通过scause判断是读写还是取指引发的缺页 然后查询登记的信息 检查地址是否处于已申请的区间以及此次访问是否符合权限 对于越界或权限错误 可以终止任务 如果属于合法的首次访问 就将地址向下按页对齐 分配并清零一个物理页 再按登记的权限建立用户映射 使用sfence.vma同步相关地址翻译 使后续访问能使用更新后的页表 保持sepc不变 返回后重新执行导致缺页的指令

6. swap 换出后，PTE 怎样表示页面失效？

   把pte的V置0 表示页表项无效 硬件不能再通过它访问原来的物理页

### 2.3 单页表与双页表

1. 共用页表时，如何切换页表？

   将新页表的token写入satp 再使用sfence.vma同步地址翻译 并清除旧的缓存翻译

2. 单页表怎样阻止用户态访问内核页？

   将内核页面对应的叶子PTE的U位设为0 页面仍保持有效映射 内核可以按R/W/X权限访问 用户态访问的时候 硬件会因为U=0拒绝访问 并触发相应的页故障

3. 单页表有哪些优点？

   减少页表切换开销
   减少地址翻译缓存的开销
   方便内核访问当前进程的用户数据

4. 本实验的双页表在何时切换页表？如果设计单页表系统，你会选择何时切换？

   在进出用户态的时候切换
   如果设计单页表系统 我会在切换到不同地址空间的进程时更换页表

## 3. 测试记录

### 用户态异常

本次完整运行中，内核终止了故意进行非法操作的应用，其他任务继续运行。

| 测例 | 触发操作 | 实际输出 |
| --- | --- | --- |
| `ch2b_bad_address` | 向地址 `0x0` 写入 | `PageFault`，`bad addr = 0x0` |
| `ch2b_bad_instructions` | 在 U 态执行 `sret` | `IllegalInstruction` |
| `ch2b_bad_register` | 在 U 态读取 `sstatus` | `IllegalInstruction` |
| `ch4_mmap1` | 写入只读映射页 | `PageFault`，`bad addr = 0x10000000` |
| `ch4_mmap2` | 读取 `prot = 2` 的映射页 | `PageFault`，`bad addr = 0x10000000` |
| `ch4b_sbrk` | 写入已经释放的堆页面 | 先输出 `Test sbrk almost OK!`，随后出现 `PageFault`，`bad addr = 0xc000` |

### 功能用例

| 测例 | 检查内容 | 实际结果 |
| --- | --- | --- |
| `ch3_sleep`、`ch3_sleep1` | 时间查询、等待和任务调度 | 输出 `Test sleep OK!`、`Test sleep1 passed!`；100ms 等待的日志差值为 101ms |
| `ch3_trace` | 系统调用计数及单字节读写 | `Test trace OK!` |
| `ch4_mmap0` | 映射后逐字节读写 | `Test 04_1 OK!` |
| `ch4_mmap3` | 拒绝重叠映射、未对齐地址和非法权限参数 | `Test 04_4 test OK!` |
| `ch4_unmap` | 解除映射后重新申请并读写 | `Test 04_5 ummap OK!` |
| `ch4_unmap2` | 拒绝含未映射页的区间和未对齐地址 | `Test 04_6 ummap2 OK!` |
| `ch4_trace1` | 拒绝访问用户不可见、未映射的地址，并拒绝写入只读页 | `Test trace_1 OK!` |

### 功能和报告检查

以下命令在 Docker 容器的 `/mnt` 目录执行。

| 命令 | 需要记录的结果 | 实际结果 |
| --- | --- | --- |
| `CARGO_BUILD_JOBS=1 make -C os build OFFLINE=1` | 内核是否编译成功 | 编译成功，出现 release 构建完成提示 |
| `CARGO_BUILD_JOBS=1 make -C os run OFFLINE=1 TEST=4 BASE=2` | 基础与练习程序的运行结果 | `num_app = 21`，各功能用例输出符合预期，最后输出 `All applications completed!` |
| `CARGO_BUILD_JOBS=1 make -C ci-user test CHAPTER=4 OFFLINE=1` | 正式检查器总成绩、`lab1` 与 `lab2` 报告检查结果、退出码 | ✅ |



## 4. 荣誉准则

### 4.1 交流与工具辅助

我使用 OpenAI Codex 辅助阅读 SV39 多级页表、物理页帧分配与回收、地址空间、Trap 和 trampoline 的代码。实现本章功能时，我参考了 Codex 给出的分段写回时间、任务系统调用计数、`sys_trace` 地址翻译与权限检查、`mmap` 参数校验与映射、`munmap` 页帧回收与区间拆分等代码示例，并亲手编辑、编译和运行实验。


对应的实现位于[页表](../os/src/mm/page_table.rs)、[地址空间与映射管理](../os/src/mm/memory_set.rs)、[任务控制块](../os/src/task/task.rs)、[任务计数和当前任务接口](../os/src/task/mod.rs)、[系统调用分发](../os/src/syscall/mod.rs)及[时间、追踪与映射系统调用](../os/src/syscall/process.rs)。

### 4.2 参考资料

- 参考[第四章教材](https://learningos.cn/rCore-Tutorial-Guide/chapter4/index.html)，学习 SV39 页表、物理页帧管理、内核与应用地址空间及地址空间切换；对应阅读位置主要为 `os/src/mm/`、`os/src/task/` 和 `os/src/trap/`。
- 对照[第四章编程练习及报告要求](https://learningos.cn/rCore-Tutorial-Guide/chapter4/7exercise.html)，确认虚拟内存下的 `sys_get_time`、`sys_trace`，以及 `mmap`、`munmap` 的参数、权限、返回值和错误条件；对应修改位置为地址空间与系统调用代码。
- 对照[课程测试仓库](https://github.com/LearningOS/rCore-Tutorial-Test)中的用例断言与运行输出，核对时间、计数、映射、解除映射及权限隔离的行为。
- 参考[官方检查器仓库](https://github.com/LearningOS/rCore-Tutorial-Checker)及本地 `ci-user/check/ch4.py`，了解成功标记、失败标记和正式评测中的报告检查要求。

### 4.3 独立完成情况

我独立完成了本次实验除以上方面之外的所有工作，包括代码与文档。 我清楚地知道，从以上方面获得的信息在一定程度上降低了实验难度，可能会影响起评分。

### 4.4 代码来源与保管

我从未使用过他人的代码，不管是原封不动地复制，还是经过了某些等价转换。 我未曾也不会向他人（含此后各届同学）复制或公开我的实验代码，我有义务妥善保管好它们。 我提交至本实验的评测系统的代码，均无意于破坏或妨碍任何计算机系统的正常运转。 我清楚地知道，以上情况均为本课程纪律所禁止，若违反，对应的实验成绩将按“-100”分计。[课程荣誉准则原文](https://learningos.cn/rCore-Camp-Guide-2025S/honorcode.html)

[第四章练习与报告要求](https://learningos.cn/rCore-Tutorial-Guide/chapter4/7exercise.html)

# Lab 1 多道程序与分时多任务

- GitHub 账号 `HeliusW`
- 实验分支 `ch3`
- 实验环境 Docker、QEMU RISC-V 64
- RustSBI 版本 `RustSBI Prototyper 0.4.1（QEMU）`

## 1. 实现总结

我实现了 `sys_trace` 的三种请求。请求 `0` 读取指定地址的一个字节，请求 `1` 将 `data` 的低 8 位写入该地址并返回 `0`，请求 `2` 查询当前任务中指定系统调用的次数。每个任务的计数保存在自己的任务控制块中。分发前先计数，既能在 `yield` 或 `exit` 切换任务前记到发起任务上，也能让 `trace` 查询自身次数时包含本次调用。

## 2. Trap 简答题

以下行号对应本仓库的 [trap.S](../os/src/trap/trap.S)。

1. 进入 `__restore` 时，第 40 行处的 `sp` 指向什么？分别在哪两种情况下进入 `__restore`？

   sp指向内核栈的TrapContext的起始地址。
   1.第一种情况是任务第一次进入用户态。内核先在任务的内核栈上构造 TrapContext ，__switch 指向 sp ，再通过 ret 跳转到 __restore .
   2.第二种情况是处理完用户态的 Trap 后返回。__alltraps 先把用户态保存为 TrapContext .
   然后等 trap_handler 返回后，程序继续执行 __restore ,最后返回用户态。

2. 第 43 至 48 行恢复了哪些 CSR？逐一说明恢复的值从哪里来，以及返回用户态时如何使用这些值。

   恢复了 sstatus , sepc , sscratch .
   (1) sstatus = sp + 32 * 8
   sret 根据 sstatus 中的 SPP 决定返回的特权级, SPP = 0 时返回 U 态
   (2) spc = sp + 33 * 8
   指令地址
   (3) sscratch = sp + 2 * 8
   后续交换 sscratch 和 sp ,把内核栈指针指向 sscratch ,给下次 trap 使用
   
   

3. 第 50 至 56 行恢复通用寄存器时，为什么跳过 `x2` 和 `x4`？

   x2 是栈指针，要留到最后恢复。
   x4 是线程指针，现在还没有用到。

4. `__restore` 的第 60 行执行 `csrrw sp, sscratch, sp` 后，`sp` 和 `sscratch` 各保存什么？

   这行指令交换了 sp 和 sscratch 。
   sp 保存了用户栈指针。sscratch 保存了当前任务的内核栈顶地址。

5. `__restore` 中哪条指令完成特权级切换？什么决定处理器返回 U 态？

   第 61 行的 sret 完成特权级切换。SPP = 0 返回 U 态。

6. `__alltraps` 的第 13 行执行 `csrrw sp, sscratch, sp` 后，`sp` 和 `sscratch` 各保存什么？

   sscratch 保存了用户栈指针。sp 保存了当前任务的内核栈顶地址。

7. 以一次用户态系统调用为例，哪条用户态指令触发进入 S 态？CPU 随后从哪个内核入口开始执行？

   用户程序执行 ecall ，U 态的环境调用异常，这个异常由 S 态处理 ，CPU进入 S 态，并跳转到 __alltraps. 
   __alltraps 先切换到内核栈并保存用户态现场，然后调用 trap_handler 处理系统调用。

## 3. 测试记录

### 用户态异常

在 QEMU 中使用 RustSBI Prototyper 0.4.1 运行基础用例时，三个应用分别触发了以下异常。内核终止了出错的应用，后续任务继续运行。

| 测例 | 触发操作 | 实际输出 |
| --- | --- | --- |
| `ch2b_bad_address` | 向地址 `0x0` 写入 | `PageFault`，日志中的 `bad addr` 为 `0x0` |
| `ch2b_bad_instructions` | 在 U 态执行 `sret` | `IllegalInstruction` |
| `ch2b_bad_register` | 在 U 态读取 `sstatus` | `IllegalInstruction` |

### 功能和报告检查

| 命令 | 需要记录的结果 | 实际结果 |
| --- | --- | --- |
| `make -C os run BASE=2` | `Test trace OK!` 及相关用例输出 | ✅ |
| `make -C ci-user test CHAPTER=3` | 通过用例数、报告检查结果和退出码 | `7/7`，找到 `lab1` 报告，退出码 `0` |

## 4. 荣誉准则

### 4.1 交流与工具辅助

我使用 OpenAI Codex 辅助阅读任务切换、任务调度和时钟中断代码。实现 `sys_trace` 时，我参考了 Codex 给出的任务计数数组、系统调用号映射、分发前计数、次数查询和单字节读写的代码示例，并亲手修改和运行实验。Codex 分析了编译报错，协助搭建报告框架和撰写实现总结，在对话中讲解了 Trap 简答题，并在提交前复跑了检查器。

对应的实现位于[任务控制块](../os/src/task/task.rs)、[计数和查询函数](../os/src/task/mod.rs)、[系统调用分发](../os/src/syscall/mod.rs)及 [`sys_trace`](../os/src/syscall/process.rs)。

### 4.2 参考资料

- 参考第三章教材，梳理任务上下文保存与恢复、`yield` 调度和时钟中断触发的抢占式调度。[第三章教材](https://learningos.cn/rCore-Camp-Guide-2025S/chapter3/index.html)
- 对照编程练习确认 `sys_trace` 的三种请求、返回值以及本次查询也计入 `trace` 次数的要求。对应实现见[系统调用分发](../os/src/syscall/mod.rs)与 [`sys_trace`](../os/src/syscall/process.rs)。[第三章编程练习](https://learningos.cn/rCore-Camp-Guide-2025S/chapter3/5exercise.html)
- 对照课程用例 `ch3_trace.rs` 的断言与运行日志，定位系统调用计数和字节读写的测试点。[课程测试仓库](https://github.com/LearningOS/rCore-Tutorial-Test)

### 4.3 独立完成情况

我独立完成了本次实验除以上方面之外的所有工作，包括代码与文档。 我清楚地知道，从以上方面获得的信息在一定程度上降低了实验难度，可能会影响起评分。

### 4.4 代码来源与保管

我从未使用过他人的代码，不管是原封不动地复制，还是经过了某些等价转换。 我未曾也不会向他人（含此后各届同学）复制或公开我的实验代码，我有义务妥善保管好它们。 我提交至本实验的评测系统的代码，均无意于破坏或妨碍任何计算机系统的正常运转。 我清楚地知道，以上情况均为本课程纪律所禁止，若违反，对应的实验成绩将按“-100”分计。[课程荣誉准则原文](https://learningos.cn/rCore-Camp-Guide-2025S/honorcode.html)



[第三章练习与报告要求](https://learningos.cn/rCore-Camp-Guide-2025S/chapter3/5exercise.html)

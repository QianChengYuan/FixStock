---
layout: home

hero:
  name: FixStock
  text: 手机维修 · 进销存一体化
  tagline: 从接单、报价、领料、收款到取机质保，一套系统管好维修门店的每一笔生意。数据保存在本地，备份与更新都更安心。
  image:
    src: /screenshots/dashboard.webp
    alt: FixStock 经营总览界面
  actions:
    - theme: brand
      text: 阅读使用文档
      link: /guide/
    - theme: alt
      text: 查看功能特性
      link: /features

features:
  - icon: 🛠️
    title: 维修全流程
    details: 从待检测、报价到维修、待取机与已完成，每一步都有清晰状态、进度时间轴和收款记录。
  - icon: 📦
    title: 库存有账可查
    details: 配件档案、移动加权平均成本、领退料、采购入库、盘点、调整报废与低库存预警。
  - icon: 💳
    title: 销售结算灵活
    details: 支持多支付方式、混合支付、整单优惠、部分收款、赊账还款、退货与作废。
  - icon: ♻️
    title: 回收也有闭环
    details: 回收配件自动入库并登记回收支出；撤销时自动冲回库存、清理支出并保留审计记录。
  - icon: 📊
    title: 经营数据看得见
    details: 经营总览、近 7 天营收趋势、近 30 天报表、技师业绩与配件毛利统计。
  - icon: 🛡️
    title: 本地优先更安心
    details: 数据保存在本机 SQLite，支持自动备份、立即备份、数据目录迁移与在线升级校验。
---

<script setup>
import { withBase } from 'vitepress'
</script>

<div class="fs-wrap fs-home-extra">
  <ReleasePanel compact />

  <section class="fs-section">
    <div class="fs-center">
      <div class="fs-eyebrow">为手机维修门店而生</div>
      <h2 class="fs-title">不止是记账，而是一套能跑通的经营工作台</h2>
      <p class="fs-lead">
        FixStock 把维修、配件、采购、销售、回收、客户和收支放进同一套桌面软件里。
        没有复杂的部署，打开就能用；关键数据留在自己手里。
      </p>
    </div>
    <div class="fs-stats">
      <div class="fs-stat"><strong>12</strong><span>核心业务模块</span></div>
      <div class="fs-stat"><strong>6 步</strong><span>维修标准闭环</span></div>
      <div class="fs-stat"><strong>5 类</strong><span>角色权限协作</span></div>
      <div class="fs-stat"><strong>100%</strong><span>本地业务数据</span></div>
    </div>
  </section>

  <section class="fs-section">
    <div class="fs-eyebrow">核心模块</div>
    <h2 class="fs-title">一个门店需要的，都安排好了</h2>
    <p class="fs-lead">从日常接单到月底复盘，各模块数据互相关联，不用在多个表格之间来回搬运。</p>
    <div class="fs-modules">
      <a class="fs-module" :href="withBase('/guide/repair')">
        <span class="fs-module__icon">🛠️</span>
        <h3>维修工单</h3>
        <p>客户送修、机型 IMEI、故障描述、报价明细、领退料、收款退款、质保与取机，全流程留痕。</p>
        <span class="fs-module__more">查看维修流程 →</span>
      </a>
      <a class="fs-module" :href="withBase('/guide/inventory')">
        <span class="fs-module__icon">📦</span>
        <h3>配件库存与采购</h3>
        <p>多分类、多品牌、适配机型、低库存预警；采购、盘点、调整、报废、出库登记一应俱全。</p>
        <span class="fs-module__more">查看库存管理 →</span>
      </a>
      <a class="fs-module" :href="withBase('/guide/sales')">
        <span class="fs-module__icon">🧾</span>
        <h3>销售开单</h3>
        <p>快速选配件加入购物车，支持改价、整单优惠、混合支付、尾款与赊账，退货也可追溯。</p>
        <span class="fs-module__more">查看销售结算 →</span>
      </a>
      <a class="fs-module" :href="withBase('/guide/customers-recycle')">
        <span class="fs-module__icon">👥</span>
        <h3>客户与回收</h3>
        <p>客户、供应商、回收单一处管理；回收旧件能搜索选择、自动入库并登记支出。</p>
        <span class="fs-module__more">查看客户与回收 →</span>
      </a>
      <a class="fs-module" :href="withBase('/guide/data-management')">
        <span class="fs-module__icon">💾</span>
        <h3>数据与备份</h3>
        <p>一键载入演示数据、按范围清空业务数据、清空前自动备份；清理时还会校验数据引用。</p>
        <span class="fs-module__more">查看数据安全 →</span>
      </a>
      <a class="fs-module" :href="withBase('/guide/settings')">
        <span class="fs-module__icon">⚙️</span>
        <h3>设置与更新</h3>
        <p>门店参数、用户权限、操作日志、业务字典，以及 GitHub Releases 在线检查更新。</p>
        <span class="fs-module__more">查看系统设置 →</span>
      </a>
    </div>
  </section>

  <section class="fs-section">
    <div class="fs-split">
      <div class="fs-split__copy">
        <div class="fs-eyebrow">维修闭环</div>
        <h2 class="fs-title">从接单到取机，每一步都有记录</h2>
        <p class="fs-lead">
          一张工单串联报价、配件、收款与质保。每个状态变化都写入时间轴，责任与金额清清楚楚。
        </p>
        <ul class="fs-list">
          <li><span><strong>标准化流转：</strong>待检测 → 检测中 → 待确认报价 → 维修中 → 待取机 → 已完成。</span></li>
          <li><span><strong>报价可拆分：</strong>工时费、维修项目、配件按项列明，支持整体报价与最终完工金额。</span></li>
          <li><span><strong>库存自动联动：</strong>领料自动出库并计入维修成本，退料自动回库；缺库存无法领用。</span></li>
          <li><span><strong>质保自动生成：</strong>收款与取机后生成质保有效期，方便后续售后查询。</span></li>
        </ul>
      </div>
      <figure class="fs-shot-frame">
        <img :src="withBase('/screenshots/repairs-detail.webp')" alt="FixStock 维修工单与详情面板" loading="lazy" />
        <figcaption>维修工单 · 详情面板展示检测、费用、收款、质保与完整时间轴</figcaption>
      </figure>
    </div>
  </section>

  <section class="fs-section">
    <div class="fs-center">
      <div class="fs-eyebrow">维修状态流</div>
      <h2 class="fs-title">状态清晰，门店协作不混乱</h2>
    </div>
    <div class="fs-flow">
      <div class="fs-flow__step"><b>1</b><strong>待检测</strong><span>登记客户<br/>与设备故障</span></div>
      <div class="fs-flow__step"><b>2</b><strong>检测中</strong><span>开始检测<br/>给出检测结论</span></div>
      <div class="fs-flow__step"><b>3</b><strong>待确认报价</strong><span>录入维修项目<br/>工时与配件报价</span></div>
      <div class="fs-flow__step"><b>4</b><strong>维修中</strong><span>客户确认后<br/>领料开始维修</span></div>
      <div class="fs-flow__step"><b>5</b><strong>待取机</strong><span>完工确认金额<br/>收款并通知取机</span></div>
      <div class="fs-flow__step"><b>6</b><strong>已完成</strong><span>客户取机<br/>生成质保记录</span></div>
    </div>
  </section>

  <section class="fs-section">
    <div class="fs-split fs-split--reverse">
      <figure class="fs-shot-frame">
        <img :src="withBase('/screenshots/inventory.webp')" alt="FixStock 配件库存页面" loading="lazy" />
        <figcaption>配件库存 · SKU、库存成本、低库存预警与近期业务动态</figcaption>
      </figure>
      <div class="fs-split__copy">
        <div class="fs-eyebrow">库存与采购</div>
        <h2 class="fs-title">库存成本，按真实进价滚动计算</h2>
        <p class="fs-lead">
          采购入库、领用出库、销售出库、回收与退货，都会同步更新库存数量与移动加权平均成本。
        </p>
        <ul class="fs-list">
          <li><span><strong>配件档案：</strong>分类、品牌、适配机型、售价、参考进价、条码与有效期。</span></li>
          <li><span><strong>低库存预警：</strong>按每个配件的最低库存阈值提醒补货。</span></li>
          <li><span><strong>采购入库：</strong>按单入库、部分到货、退货、取消与金额核算。</span></li>
          <li><span><strong>库存管理：</strong>库存流水、库存盘点、调整/报废与出库登记。</span></li>
        </ul>
      </div>
    </div>
  </section>

  <section class="fs-section fs-section--soft">
    <div class="fs-center">
      <div class="fs-eyebrow">真实界面</div>
      <h2 class="fs-title">干净、克制、为高频操作设计</h2>
      <p class="fs-lead">
        支持浅色与深色主题，核心页面一屏内完成工作。以下均为 FixStock 实际运行界面截图。
      </p>
    </div>
    <div class="fs-gallery">
      <figure class="fs-shot-frame fs-shot-frame--wide">
        <img :src="withBase('/screenshots/dashboard.webp')" alt="FixStock 经营总览实际界面" loading="lazy" />
        <figcaption>经营总览 · 今日维修、库存预警、今日营收、工单进度、进销存与状态占比</figcaption>
      </figure>
      <figure class="fs-shot-frame">
        <img :src="withBase('/screenshots/sales.webp')" alt="FixStock 销售开单实际界面" loading="lazy" />
        <figcaption>销售开单 · 选配件、改价、优惠与多种支付方式</figcaption>
      </figure>
      <figure class="fs-shot-frame">
        <img :src="withBase('/screenshots/recycle.webp')" alt="FixStock 回收单实际界面" loading="lazy" />
        <figcaption>回收单 · 有效回收单、回收数量与金额统计</figcaption>
      </figure>
      <figure class="fs-shot-frame">
        <img :src="withBase('/screenshots/reports.webp')" alt="FixStock 数据报表实际界面" loading="lazy" />
        <figcaption>数据报表 · 近 30 天营收趋势、售价排行与工程师业绩</figcaption>
      </figure>
      <figure class="fs-shot-frame">
        <img :src="withBase('/screenshots/inventory.webp')" alt="FixStock 配件库存实际界面" loading="lazy" />
        <figcaption>配件库存 · SKU、库存成本、预警与近期业务动态</figcaption>
      </figure>
    </div>
  </section>

  <section class="fs-section">
    <div class="fs-split">
      <div class="fs-split__copy">
        <div class="fs-eyebrow">数据自主可控</div>
        <h2 class="fs-title">你的数据，始终在自己手里</h2>
        <p class="fs-lead">
        FixStock 采用本地 SQLite 数据库，无需购买服务器。备份、迁移和清理边界都清晰可见。
        </p>
        <ul class="fs-list">
          <li><span><strong>自动备份：</strong>启动时检查，超过 24 小时未备份就自动备份，保留最近 7 份。</span></li>
          <li><span><strong>按范围清空：</strong>可只清理客户、库存、工单、采购、销售、回收、收支或日志，不再只能全部清空。</span></li>
          <li><span><strong>清空前备份：</strong>执行清空前先备份完整数据库；若存在引用关系会明确提示同时勾选。</span></li>
          <li><span><strong>演示数据：</strong>空库可一键载入一整套演示业务数据，快速体验完整流程。</span></li>
        </ul>
      </div>
      <figure class="fs-shot-frame">
        <img :src="withBase('/screenshots/reports.webp')" alt="FixStock 报表与数据运营界面" loading="lazy" />
        <figcaption>每一次入库、出库、收款和回收，都会沉淀为可查看的经营数据</figcaption>
      </figure>
    </div>

<div class="fs-cta">
  <div>
    <h2>准备好把门店业务管起来了吗？</h2>
    <p>下载最新版 Windows 客户端，或先从使用文档了解完整流程。</p>
  </div>
  <div class="fs-cta__actions">
    <a class="fs-btn fs-btn--primary fs-btn--large" :href="withBase('/download')">前往下载</a>
    <a class="fs-btn fs-btn--ghost" :href="withBase('/guide/quick-start')">快速上手</a>
  </div>
</div>
  </section>
</div>

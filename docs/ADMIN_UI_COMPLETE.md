# Admin UI Complete - Frontend Components

This document describes the new admin UI components implemented for PR #6.

## Overview

The admin UI has been completely enhanced with modular JavaScript components for:
- **Import/Export QCM** with drag & drop
- **Preview Mode** for exam visualization
- **Cohorts Management** with CRUD operations
- **Exam Sessions (Runs)** management
- **Accommodations Editor** for accessibility settings

## File Structure

```
public/
├── static/
│   ├── js/
│   │   ├── admin-import.js          # Import/Export functionality
│   │   ├── admin-preview.js         # Preview mode
│   │   ├── admin-cohorts.js         # Cohorts & Runs management
│   │   └── admin-accommodations.js  # Accommodations editor
│   ├── css/
│   │   └── admin.css                # All admin UI styles
│   ├── app.js                       # Main application (updated)
│   └── app.css                      # Base styles
├── index.html                       # Main HTML (updated with new imports)
```

## Features

### 1. Import/Export QCM (CDC §17)

**File:** `public/static/js/admin-import.js`

#### Import Features:
- **Drag & Drop Zone**: Visual dropzone with hover effects
- **Format Detection**: Automatic detection of JSON/CSV formats
- **CSV Parsing**: Intelligent CSV parser handling quoted fields
- **JSON Parsing**: Full JSON validation with metadata support
- **Preview**: Shows statistics, errors, and first 5 questions before import
- **Validation**: Real-time error detection during parsing

#### Export Features:
- **Format Selection**: Choose between JSON or CSV export
- **Options**: Toggle inclusion of explanations
- **Modal Interface**: Clean modal for export configuration

#### Usage:
```javascript
// Initialize on admin page load
QcmImport.init();

// Export exam
QcmExport.showExportModal('exam_version_id_here');
```

### 2. Preview Mode (CDC §17)

**File:** `public/static/js/admin-preview.js`

#### Features:
- **Fullscreen Preview**: Overlay covering entire viewport
- **Question Navigation**: Previous/Next buttons + progress dots
- **Simulated Timer**: Countdown timer for realistic preview
- **Warning Banner**: Clear indication that it's preview mode
- **Question Types**: Supports SCQ, MCQ display
- **Tags Display**: Shows question tags if available

#### Usage:
```javascript
// Open preview for an exam
QcmPreview.open('exam_version_id_here');

// Close preview
QcmPreview.close();
```

### 3. Cohorts & Runs Management (CDC §4)

**File:** `public/static/js/admin-cohorts.js`

#### Cohorts Features:
- **CRUD Operations**: Create, Read, Update, Delete cohorts
- **Member Management**: View and manage cohort members
- **CSV Import**: Import members from CSV file
- **Member Count**: Display number of students per cohort

#### Runs Features:
- **Session Creation**: Schedule exam sessions for cohorts
- **Status Management**: Track sessions (SCHEDULED, OPEN, CLOSED)
- **Quick Actions**: Open/Close sessions with one click
- **Results View**: Access session results

#### Usage:
```javascript
// Initialize on admin page load
CohortsManager.init();
RunsManager.init();

// Programmatic actions
CohortsManager.showCreateModal();
RunsManager.openNow('run_id_here');
```

### 4. Accommodations Editor (CDC §28)

**File:** `public/static/js/admin-accommodations.js`

#### Features:
- **Time Multiplier**: Slider for 0.5x to 4x time adjustments
- **Fixed Extra Time**: Additional minutes (0-120)
- **Visual Accessibility**:
  - Large font option (150%)
  - High contrast mode
  - Screen reader optimization
- **Notes Field**: Admin-only notes (max 1000 chars)

#### Usage:
```javascript
// Open accommodations editor for user
AccommodationsEditor.open('user_id_here');
```

### 5. Styling (admin.css)

**File:** `public/static/css/admin.css`

#### Key Components:
- **Dropzone**: Interactive drag & drop area with hover effects
- **Modal**: Centered modal with backdrop, multiple sizes
- **Data Tables**: Responsive tables with hover effects
- **Status Badges**: Color-coded badges for different states
- **Buttons**: Multiple button styles (primary, success, warning, danger)
- **Admin Tabs**: Tab navigation for different sections
- **Toast Notifications**: Bottom-right notifications
- **Progress Elements**: Loading bars and spinners
- **Responsive Design**: Mobile-friendly breakpoints

## Integration

The components are integrated into the main application in `app.js`:

```javascript
// In renderAdmin() function
const adminTabsCard = el("div",{class:"card"});
// ... tab buttons and panels ...

// Initialize modules after DOM is ready
setTimeout(() => {
  if (typeof QcmImport !== 'undefined') QcmImport.init();
  if (typeof CohortsManager !== 'undefined') CohortsManager.init();
  if (typeof RunsManager !== 'undefined') RunsManager.init();
}, 100);
```

## API Endpoints Expected

The frontend expects these backend endpoints:

### Import/Export
- `POST /admin/qcm/import` - Import QCM from JSON/CSV
- `GET /admin/qcm/:id/export` - Export QCM (format, explanations params)
- `GET /admin/qcm/:id/preview` - Get preview data

### Cohorts
- `GET /admin/cohorts` - List all cohorts
- `POST /admin/cohorts` - Create cohort
- `GET /admin/cohorts/:id` - Get cohort details
- `PUT /admin/cohorts/:id` - Update cohort
- `DELETE /admin/cohorts/:id` - Delete cohort
- `GET /admin/cohorts/:id/members` - List members
- `POST /admin/cohorts/:id/import` - Import members from CSV
- `DELETE /admin/cohorts/:id/members/:userId` - Remove member

### Runs
- `GET /admin/runs` - List all exam sessions
- `POST /admin/runs` - Create exam session
- `POST /admin/runs/:id/open` - Open session now
- `POST /admin/runs/:id/close` - Close session now
- `GET /admin/runs/:id/results` - Get session results

### Accommodations
- `GET /admin/users/:id/accommodations` - Get user accommodations
- `PUT /admin/users/:id/accommodations` - Update accommodations

### Supporting
- `GET /admin/exams` - List exams for selection

## Browser Compatibility

All components use modern JavaScript features:
- ES6+ syntax (const, let, arrow functions, template literals)
- Async/await for API calls
- Fetch API for HTTP requests
- DOM manipulation without jQuery
- No external dependencies

Tested with:
- Chrome/Edge 90+
- Firefox 88+
- Safari 14+

## Security Considerations

1. **Input Validation**: All user input is escaped using `escapeHtml()` method
2. **CSRF**: Assumes backend handles CSRF tokens
3. **Authentication**: Components check for admin role via `state.me.role`
4. **XSS Prevention**: HTML is escaped before insertion
5. **File Upload**: Only JSON/CSV files accepted

## Accessibility

- Semantic HTML structure
- ARIA labels for screen readers
- Keyboard navigation support
- High contrast mode option
- Focus management in modals
- Screen reader optimized option in accommodations

## Styling Variables

Admin CSS uses CSS variables from `app.css`:
```css
--bg: #0b0f14;
--card: #111826;
--text: #e6edf3;
--muted: #9fb2c5;
--border: #223145;
--danger: #ff5c5c;
--warn: #ffb020;
--ok: #2ecc71;
--btn: #172235;
--btn2: #1e2b43;
```

## Future Enhancements

Potential improvements:
- [ ] Bulk operations for cohorts
- [ ] Advanced filtering for sessions
- [ ] Export statistics to CSV/Excel
- [ ] Preview with interactive answer validation
- [ ] Drag & drop reordering of questions
- [ ] Real-time collaboration on drafts
- [ ] Version history for exams
- [ ] Template library for common exam types

## Testing

To test the UI components:
1. Build and run the Rust server: `cargo run`
2. Navigate to `/` and login as admin
3. Click on "Admin" tab
4. Access "Administration avancée" section
5. Test each tab (Import/Export, Cohortes, Sessions)

For standalone testing:
- Use the test HTML file to verify styling and basic interactions
- All JavaScript syntax validated with Node.js

## Troubleshooting

**Issue**: Modules not initializing
- **Solution**: Check browser console for errors, ensure scripts loaded in correct order

**Issue**: Styles not applying
- **Solution**: Verify `admin.css` is loaded after `app.css` in `index.html`

**Issue**: API calls failing
- **Solution**: Check backend endpoints are implemented and CORS configured

**Issue**: Modal not closing
- **Solution**: Ensure event listeners are properly attached

## License

Same as main project.
